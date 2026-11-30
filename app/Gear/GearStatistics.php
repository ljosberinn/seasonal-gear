<?php

namespace App\Gear;

use Illuminate\Support\Collection;
use Illuminate\Support\Facades\Config;

/**
 * Aggregates season content (raid, tier set, dungeon) for the statistics pages: how many items each
 * spec can use, which secondary stats they carry, and where a spec or instance comes up short.
 *
 * @phpstan-type Profile array{items: int, rated: int, presence: array<string, int>, pairs: array<string, int>}
 */
class GearStatistics
{
    /** Other sources' gear either can't reach the top upgrade track or picks its own stats, so it would blur the picture. */
    public const array SOURCES = ['raid', 'tier', 'dungeon'];

    /** Every spec gets a full tier set in the same slots, so a per-source breakdown leaves tier out rather than repeat it on every row. */
    public const array BREAKDOWN_SOURCES = ['raid', 'dungeon'];

    public const array STAT_NAMES = ['crit' => 'Critical Strike', 'haste' => 'Haste', 'mastery' => 'Mastery', 'vers' => 'Versatility'];

    /** Below this many rated items, a share swings too much on a single item to call it a lean. */
    private const int MIN_RATED_FOR_SKEW = 15;

    /** @var array<string, list<array<string, mixed>>> every item under '', then by class and by class/spec */
    private array $usableItems = [];

    public function __construct(private readonly GearCatalog $catalog) {}

    /**
     * Secondary pairs in a fixed order, e.g. `crit-haste`.
     *
     * @return list<string>
     */
    public static function pairKeys(): array
    {
        $keys = [];

        foreach (Stat::SECONDARY_KEYS as $index => $first) {
            foreach (array_slice(Stat::SECONDARY_KEYS, $index + 1) as $second) {
                $keys[] = "{$first}-{$second}";
            }
        }

        return $keys;
    }

    /**
     * How often each secondary and each pair of secondaries appears. Items without fixed secondaries
     * (most trinkets) count toward `items` but not `rated`.
     *
     * @param  list<array<string, mixed>>  $items
     * @return Profile
     */
    public static function profile(array $items): array
    {
        $presence = array_fill_keys(Stat::SECONDARY_KEYS, 0);
        $pairs = array_fill_keys(self::pairKeys(), 0);
        $rated = 0;

        foreach ($items as $item) {
            if ($item['choiceStats'] || $item['secondaries'] === []) {
                continue;
            }

            $rated++;
            $stats = array_values(array_intersect(Stat::SECONDARY_KEYS, array_keys($item['secondaries'])));

            foreach ($stats as $stat) {
                $presence[$stat]++;
            }

            if (count($stats) === 2) {
                $pairs[implode('-', $stats)]++;
            }
        }

        return ['items' => count($items), 'rated' => $rated, 'presence' => $presence, 'pairs' => $pairs];
    }

    /**
     * Share of rated items that carry `$stat` (a secondary, or a pair key).
     *
     * @param  Profile  $profile
     */
    public static function share(array $profile, string $stat): float
    {
        $count = $profile['presence'][$stat] ?? $profile['pairs'][$stat];

        return $profile['rated'] === 0 ? 0.0 : $count / $profile['rated'];
    }

    /**
     * Takeaways for the summary page, as data so the page can show spec and instance icons and stat colors.
     *
     * @param  array{profile: Profile, bySource: array<string, int>}  $overall
     * @param  list<array{profile: Profile, coverage: array<string, int|null>}>  $specs
     * @param  list<array{profile: Profile}>  $instances
     * @return array{
     *     items?: array{fewest: array<string, mixed>, most: array<string, mixed>},
     *     stats?: array{rarest: string, rarestShare: float, commonest: string, commonestShare: float},
     *     gaps?: array{specs: int, of: int, slot: string, slotSpecs: int},
     *     lean?: array{instance: array<string, mixed>, stat: string, share: float, overall: float},
     * }
     */
    public static function highlights(array $overall, array $specs, array $instances): array
    {
        $highlights = [];

        if ($specs !== []) {
            $byItems = collect($specs)->sortBy(fn (array $spec): int => $spec['profile']['items']);
            $highlights['items'] = ['fewest' => $byItems->first(), 'most' => $byItems->last()];
        }

        if ($overall['profile']['rated'] > 0) {
            $shares = collect(Stat::SECONDARY_KEYS)->mapWithKeys(fn (string $stat): array => [$stat => self::share($overall['profile'], $stat)])->sort();
            $highlights['stats'] = [
                'rarest' => $shares->keys()->first(),
                'rarestShare' => $shares->first(),
                'commonest' => $shares->keys()->last(),
                'commonestShare' => $shares->last(),
            ];
        }

        $gapSlots = [];
        $specsWithGaps = 0;

        foreach ($specs as $spec) {
            $gaps = array_keys(array_filter($spec['coverage'], fn (?int $count): bool => $count === 0));
            $specsWithGaps += $gaps === [] ? 0 : 1;

            foreach ($gaps as $slot) {
                $gapSlots[$slot] = ($gapSlots[$slot] ?? 0) + 1;
            }
        }

        if ($gapSlots !== []) {
            arsort($gapSlots);
            $highlights['gaps'] = ['specs' => $specsWithGaps, 'of' => count($specs), 'slot' => array_key_first($gapSlots), 'slotSpecs' => reset($gapSlots)];
        }

        $leans = [];

        foreach ($instances as $instance) {
            if ($instance['profile']['rated'] < self::MIN_RATED_FOR_SKEW) {
                continue;
            }

            foreach (Stat::SECONDARY_KEYS as $stat) {
                $leans[] = ['instance' => $instance, 'stat' => $stat, 'share' => self::share($instance['profile'], $stat), 'overall' => self::share($overall['profile'], $stat)];
            }
        }

        if ($leans !== []) {
            $highlights['lean'] = collect($leans)->sortByDesc(fn (array $lean): float => abs($lean['share'] - $lean['overall']))->first();
        }

        return $highlights;
    }

    /**
     * @return array{profile: Profile, bySource: array<string, int>}
     */
    public function overall(): array
    {
        $items = $this->catalog->fromSources(self::SOURCES);

        return ['profile' => self::profile($items), 'bySource' => $this->countBySource($items)];
    }

    /**
     * One row per spec, classes alphabetically.
     *
     * @return list<array{classKey: string, specKey: string, className: string, specName: string, color: string, icon: string, bySource: array<string, int>, profile: Profile, coverage: array<string, int|null>}>
     */
    public function specs(): array
    {
        $rows = [];

        foreach (collect(Config::array('classes'))->sortBy('name') as $classKey => $class) {
            foreach ($class['specs'] as $specKey => $spec) {
                $usable = $this->usableItems($classKey, $specKey);
                $seasonal = $this->seasonal($usable);

                $rows[] = [
                    'classKey' => $classKey,
                    'specKey' => $specKey,
                    'className' => $class['name'],
                    'specName' => $spec['name'],
                    'color' => $class['color'],
                    'icon' => $spec['icon'],
                    'bySource' => $this->countBySource($seasonal),
                    'profile' => self::profile($seasonal),
                    'coverage' => $this->coverage($usable, $seasonal),
                ];
            }
        }

        return $rows;
    }

    /**
     * @return array{bySource: array<string, int>, profile: Profile, slots: array<string, array{items: int, bySource: array<string, int>, pairs: array<string, int>, other: int}>}
     */
    public function spec(string $classKey, string $specKey): array
    {
        $usable = $this->usableItems($classKey, $specKey);
        $seasonal = $this->seasonal($usable);
        $slots = [];

        foreach ($this->coverage($usable, $seasonal) as $slot => $count) {
            if ($count === null) {
                continue;
            }

            $inSlot = array_values(array_filter($seasonal, fn (array $item): bool => $item['slot'] === $slot));
            $profile = self::profile($inSlot);

            $slots[$slot] = [
                'items' => $count,
                'bySource' => $this->countBySource($inSlot),
                'pairs' => $profile['pairs'],
                // single-secondary and stat-less items (most trinkets) have no pair column
                'other' => $profile['items'] - array_sum($profile['pairs']),
            ];
        }

        return ['bySource' => $this->countBySource($seasonal), 'profile' => self::profile($seasonal), 'slots' => $slots];
    }

    /**
     * Raids first in `GearCatalog::raidOrder()`, then dungeons by name. Tier pieces count toward the
     * raid whose tokens they come from.
     *
     * @return list<array{id: int, name: string, type: string, icon: ?string, profile: Profile}>
     */
    public function instances(): array
    {
        $groups = [];

        foreach ($this->catalog->fromSources(self::SOURCES) as $item) {
            foreach ($item['sources'] as $source) {
                if ($source['instanceId'] === null) {
                    continue;
                }

                $groups[$source['instanceId']]['name'] = $source['instance'];
                $groups[$source['instanceId']]['type'] = $source['type'] === 'dungeon' ? 'dungeon' : 'raid';
                $groups[$source['instanceId']]['items'][$item['id']] = $item;
            }
        }

        $rows = [];
        $icons = $this->catalog->instances();

        foreach ($groups as $id => $group) {
            $rows[] = [
                'id' => $id,
                'name' => $group['name'],
                'type' => $group['type'],
                'icon' => $icons[$id]['icon'] ?? null,
                'profile' => self::profile(array_values($group['items'])),
            ];
        }

        $raidOrder = array_flip($this->catalog->raidOrder());
        $sortKey = fn (array $row): array => [$row['type'] === 'dungeon', $raidOrder[$row['id']] ?? PHP_INT_MAX, $row['name']];
        usort($rows, fn (array $a, array $b): int => $sortKey($a) <=> $sortKey($b));

        return $rows;
    }

    /**
     * Encounters and loot follow the Adventure Guide, with items that have no encounter last under
     * their source type in `SOURCES` order, so the lieutenants' BoEs come before tier pieces. The
     * loot lists tier pieces under the boss that drops their token, each encounter's items by slot,
     * then name, with the rank to link. The per-encounter stat profiles rate tier pieces apart, since
     * a boss's pieces for every class would outweigh its own loot.
     *
     * @return array{name: string, type: string, icon: ?string, profile: Profile, encounters: list<array{name: string, icon: ?string, profile: Profile}>, loot: list<array{name: string, icon: ?string, items: list<array<string, mixed>>}>, armor: array<string, array<string, int>>}|null
     */
    public function instance(int $instanceId): ?array
    {
        $items = [];
        $encounters = [];
        $loot = [];
        $name = null;
        $type = 'raid';

        foreach ($this->catalog->fromSources(self::SOURCES) as $item) {
            foreach ($item['sources'] as $source) {
                if ($source['instanceId'] !== $instanceId) {
                    continue;
                }

                $name = $source['instance'];
                $type = $source['type'] === 'dungeon' ? 'dungeon' : $type;
                $items[$item['id']] = $item;
                $typeName = GearCatalog::SOURCE_TYPES[$source['type']];
                $lootGroup = $source['encounterId'] ?? $source['type'];
                $loot[$lootGroup]['name'] = $source['encounter'] ?? $typeName;
                $loot[$lootGroup]['items'][$item['id']] = [...$item, 'rank' => $this->catalog->rankFor($item, null)];
                $encounterGroup = $source['type'] === 'tier' ? 'tier' : $lootGroup;
                $encounters[$encounterGroup]['name'] = $source['type'] === 'tier' ? $typeName : $loot[$lootGroup]['name'];
                $encounters[$encounterGroup]['items'][$item['id']] = $item;
            }
        }

        if ($name === null) {
            return null;
        }

        $armor = [];

        foreach ($items as $item) {
            if (Slot::from($item['slot'])->isArmor()) {
                $armorType = GearCatalog::typeLabel($item);
                $armor[$item['slot']][$armorType] = ($armor[$item['slot']][$armorType] ?? 0) + 1;
            }
        }

        $instance = $this->catalog->instances()[$instanceId] ?? [];
        $encounterOrder = array_flip($instance['encounters'] ?? []);
        $sourceOrder = array_flip(self::SOURCES);
        $encounterIcons = $this->catalog->encounterIcons();
        $inJournalOrder = fn (array $groups): Collection => collect($groups)
            ->sortBy(fn (array $group, int|string $key): int => $encounterOrder[$key] ?? count($encounterOrder) + $sourceOrder[$key]);

        return [
            'name' => $name,
            'type' => $type,
            'icon' => $instance['icon'] ?? null,
            'profile' => self::profile(array_values($items)),
            'encounters' => $inJournalOrder($encounters)
                ->map(fn (array $encounter, int|string $group): array => [
                    'name' => $encounter['name'],
                    'icon' => $encounterIcons[$group] ?? null,
                    'profile' => self::profile(array_values($encounter['items'])),
                ])
                ->values()
                ->all(),
            'loot' => $inJournalOrder($loot)
                ->map(fn (array $encounter, int|string $group): array => [
                    'name' => $encounter['name'],
                    'icon' => $encounterIcons[$group] ?? null,
                    'items' => self::bySlotThenName($encounter['items']),
                ])
                ->values()
                ->all(),
            'armor' => $armor,
        ];
    }

    /**
     * @param  array<array-key, array<string, mixed>>  $items
     * @return list<array<string, mixed>>
     */
    private static function bySlotThenName(array $items): array
    {
        $slotOrder = array_flip(array_column(Slot::cases(), 'value'));

        usort($items, fn (array $a, array $b): int => [$slotOrder[$a['slot']], $a['name']] <=> [$slotOrder[$b['slot']], $b['name']]);

        return $items;
    }

    /**
     * Items the spec can use from any source, so a slot season content leaves empty can be told apart
     * from a slot the spec never fills.
     *
     * @return list<array<string, mixed>>
     */
    private function usableItems(string $classKey, string $specKey): array
    {
        $class = config("classes.{$classKey}");

        // narrowing by class first spares most per-spec checks
        $this->usableItems[$classKey] ??= array_values(array_filter(
            $this->usableItems[''] ??= $this->catalog->fromSources([]),
            fn (array $item): bool => $this->catalog->isUsableBy($item, $class, []),
        ));

        return $this->usableItems["{$classKey}/{$specKey}"] ??= array_values(array_filter(
            $this->usableItems[$classKey],
            fn (array $item): bool => $this->catalog->isUsableBy($item, $class, [$specKey]),
        ));
    }

    /**
     * @param  list<array<string, mixed>>  $items
     * @return list<array<string, mixed>>
     */
    private function seasonal(array $items): array
    {
        return array_values(array_filter($items, fn (array $item): bool => array_intersect(array_column($item['sources'], 'type'), self::SOURCES) !== []));
    }

    /**
     * @param  list<array<string, mixed>>  $items
     * @return array<string, int> items per source type; an item from several types counts for each
     */
    private function countBySource(array $items): array
    {
        $counts = array_fill_keys(self::SOURCES, 0);

        foreach ($items as $item) {
            foreach (array_unique(array_column($item['sources'], 'type')) as $type) {
                if (isset($counts[$type])) {
                    $counts[$type]++;
                }
            }
        }

        return $counts;
    }

    /**
     * @param  list<array<string, mixed>>  $usable
     * @param  list<array<string, mixed>>  $seasonal
     * @return array<string, int|null> season items per slot; null when no source at all has one for the spec
     */
    private function coverage(array $usable, array $seasonal): array
    {
        $usableSlots = array_count_values(array_column($usable, 'slot'));
        $seasonalSlots = array_count_values(array_column($seasonal, 'slot'));
        $coverage = [];

        foreach (Slot::cases() as $slot) {
            $coverage[$slot->value] = isset($usableSlots[$slot->value]) ? $seasonalSlots[$slot->value] ?? 0 : null;
        }

        return $coverage;
    }
}
