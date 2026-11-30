<?php

namespace App\Gear;

use Illuminate\Support\Collection;
use Illuminate\Support\Facades\File;
use RuntimeException;

/**
 * Read side of the dataset written by `gear:import`.
 *
 * @phpstan-type Instance array{name: string, achievementId: ?int, icon: ?string, encounters: list<int>}
 * @phpstan-type Dataset array{build: string, wowheadPath?: string, season: array{slug: string, name: string}, instances: array<int, Instance>, encounters: array<int, array{achievementId: int, icon: ?string}>, tracks: array<string, string>, items: list<array<string, mixed>>, sources: list<array<string, mixed>>}
 */
class GearCatalog
{
    /**
     * Source types the site shows. `gear:import` still collects catalyst items, but they're left out
     * here until the catalyst is usable this season.
     */
    public const array SOURCE_TYPES = [
        'raid' => 'Raid',
        'tier' => 'Tier Set',
        'dungeon' => 'Dungeon',
        'delve' => 'Delves',
        'world' => 'World',
        'crafted' => 'Crafted',
    ];

    /** Picked when the request names no sources. */
    public const array DEFAULT_SOURCE_TYPES = ['raid', 'tier', 'dungeon'];

    /** Source types a raid boss drops, tier pieces through its tokens; picking a boss narrows both. */
    public const array ENCOUNTER_SOURCE_TYPES = ['raid', 'tier'];

    /** Secondaries at least this share of the next higher one read as roughly equal. */
    private const float NEAR_EQUAL_RATIO = 0.9;

    private const int ITEM_CLASS_WEAPON = 2;

    private const int ARMOR_SUBCLASS_SHIELD = 6;

    private const int INVENTORY_TYPE_HELD_IN_OFF_HAND = 23;

    private const array WEAPON_TYPES = [
        0 => 'Axe', 1 => 'Axe', 2 => 'Bow', 3 => 'Gun', 4 => 'Mace', 5 => 'Mace', 6 => 'Polearm', 7 => 'Sword',
        8 => 'Sword', 9 => 'Warglaive', 10 => 'Staff', 13 => 'Fist Weapon', 15 => 'Dagger', 16 => 'Thrown', 18 => 'Crossbow', 19 => 'Wand',
        20 => 'Fishing Pole',
    ];

    private const array ARMOR_TYPES = [1 => 'Cloth', 2 => 'Leather', 3 => 'Mail', 4 => 'Plate', 6 => 'Shield'];

    /** @var Dataset|null */
    private ?array $dataset = null;

    public function __construct(private readonly string $path) {}

    /**
     * @return array{build: string, season: array{slug: string, name: string}, wowheadPath: ?string}
     */
    public function meta(): array
    {
        $dataset = $this->dataset();

        return ['build' => $dataset['build'], 'season' => $dataset['season'], 'wowheadPath' => $dataset['wowheadPath'] ?? null];
    }

    /**
     * Season instances, each with its journal encounter IDs in Adventure Guide order.
     *
     * @return array<int, Instance> by journal instance ID
     */
    public function instances(): array
    {
        return $this->dataset()['instances'];
    }

    /**
     * Each boss's own achievement icon, else its instance's. Only raid bosses have achievements of
     * their own, so dungeon bosses show their dungeon.
     *
     * @return array<int, string> by journal encounter ID
     */
    public function encounterIcons(): array
    {
        $ownIcons = $this->dataset()['encounters'];
        $icons = [];

        foreach ($this->instances() as $instance) {
            foreach ($instance['encounters'] as $encounterId) {
                $icons[$encounterId] = $ownIcons[$encounterId]['icon'] ?? $instance['icon'];
            }
        }

        return array_filter($icons);
    }

    /**
     * Raids by relevance: the one whose bosses drop tier tokens is the season's main raid, then the
     * one with the most bosses, which also leads when no tier piece could be traced to its token.
     * Smaller raids follow in journal order. `SeasonResolver::primaryRaid()` applies the same rule to
     * tie lieutenant drops to the main raid.
     *
     * @return list<int> journal instance IDs
     */
    public function raidOrder(): array
    {
        $instances = $this->instances();
        $sources = collect($this->dataset()['sources'])->whereIn('type', self::ENCOUNTER_SOURCE_TYPES)->whereNotNull('instanceId');
        $tierInstances = $sources->where('type', 'tier')->pluck('instanceId')->flip();
        $sortKey = fn (int $id): array => [! $tierInstances->has($id), -count($instances[$id]['encounters'] ?? []), $id];
        $ids = $sources->pluck('instanceId')->unique()->values()->all();

        usort($ids, fn (int $a, int $b): int => $sortKey($a) <=> $sortKey($b));

        return $ids;
    }

    /**
     * Raids in `raidOrder()`, each with its bosses that drop loot in Adventure Guide order.
     *
     * @return array<int, array{name: string, encounters: array<int, string>}> by journal instance ID, encounter names by journal encounter ID
     */
    public function raids(): array
    {
        $instances = $this->instances();
        $raidOrder = array_flip($this->raidOrder());

        return collect($this->dataset()['sources'])
            ->filter(fn (array $source): bool => in_array($source['type'], self::ENCOUNTER_SOURCE_TYPES, true) && $source['encounterId'] !== null)
            ->groupBy('instanceId')
            ->map(function (Collection $sources, int $instanceId) use ($instances): array {
                $journalOrder = array_flip($instances[$instanceId]['encounters'] ?? []);

                return [
                    'name' => $sources->first()['instance'],
                    'encounters' => $sources
                        ->pluck('encounter', 'encounterId')
                        ->sortBy(fn (string $name, int $id): int => $journalOrder[$id] ?? PHP_INT_MAX)
                        ->all(),
                ];
            })
            ->sortBy(fn (array $raid, int $instanceId): int => $raidOrder[$instanceId])
            ->all();
    }

    /**
     * @return array<int, string> journal encounter ID => name of every raid boss in `raids()`
     */
    public function raidEncounters(): array
    {
        return array_replace([], ...array_column($this->raids(), 'encounters'));
    }

    /**
     * @return array<string, string> upgrade track key => name, lowest first
     */
    public function tracks(): array
    {
        return $this->dataset()['tracks'];
    }

    /**
     * Item sets with at least one piece from a shown source type.
     *
     * @return array<int, string> item set ID => name, by name
     */
    public function itemSets(): array
    {
        return collect($this->fromSources([]))
            ->pluck('itemSet')
            ->filter()
            ->pluck('name', 'id')
            ->sort()
            ->all();
    }

    /**
     * Item sets whose pieces only some classes can use, i.e. tier sets.
     *
     * @return list<int> item set IDs
     */
    public function classSetIds(): array
    {
        return collect($this->fromSources([]))
            ->filter(fn (array $item): bool => $item['itemSet'] !== null && $item['allowableClass'] > 0)
            ->pluck('itemSet.id')
            ->unique()
            ->values()
            ->all();
    }

    /**
     * @return list<array<string, mixed>> items with their `sources` and the `rank` to link, highest
     *                                    potential item level first
     */
    public function search(GearFilter $filter): array
    {
        $results = [];

        foreach ($this->fromSources($filter->sources, $filter->encounter) as $item) {
            if ($this->matches($item, $filter)) {
                $results[] = [...$item, 'rank' => $this->rankFor($item, $filter->track)];
            }
        }

        usort($results, fn (array $a, array $b): int => [$b['itemLevel'] ?? 0, $this->statWeight($b, $filter), $a['name']]
            <=> [$a['itemLevel'] ?? 0, $this->statWeight($a, $filter), $b['name']]);

        return $results;
    }

    /**
     * Unsorted and unfiltered apart from the sources, for callers that aggregate rather than list.
     *
     * @param  list<string>  $sources  source types to include; empty means all
     * @param  int|null  $encounter  journal encounter ID that raid and tier sources must drop from; null means any boss
     * @return list<array<string, mixed>> items with their `sources` of those types
     */
    public function fromSources(array $sources, ?int $encounter = null): array
    {
        $dataset = $this->dataset();
        $sourcesByItem = [];

        foreach ($dataset['sources'] as $source) {
            if (! isset(self::SOURCE_TYPES[$source['type']]) || ! self::isFromEncounter($source, $encounter)) {
                continue;
            }

            if ($sources === [] || in_array($source['type'], $sources, true)) {
                $sourcesByItem[$source['itemId']][] = $source;
            }
        }

        $results = [];

        foreach ($dataset['items'] as $item) {
            if (isset($sourcesByItem[$item['id']])) {
                $results[] = [...$item, 'sources' => $sourcesByItem[$item['id']]];
            }
        }

        return $results;
    }

    /**
     * Result count per filter option, each counted against the other groups' active filters so it
     * previews what picking that option yields. Stats are AND-ed, so a stat counts items that also
     * have every already picked stat. The picked boss narrows the raid and tier counts, but not the
     * boss options or all sources, which replace it.
     *
     * @return array{slots: array<string, int>, stats: array<string, int>, sources: array<string, int>, itemSets: array<int, int>, encounters: array<int, int>, anySlot: int, anyStat: int, anySource: int, anyItemSet: int, hasItemSet: int, anyEncounter: int}
     */
    public function counts(GearFilter $filter): array
    {
        $dataset = $this->dataset();
        $sourcesByItem = [];

        foreach ($dataset['sources'] as $source) {
            if (isset(self::SOURCE_TYPES[$source['type']])) {
                $sourcesByItem[$source['itemId']][] = $source;
            }
        }

        $counts = [
            'slots' => array_fill_keys(array_column(Slot::cases(), 'value'), 0),
            'stats' => array_fill_keys(Stat::SECONDARY_KEYS, 0),
            'sources' => array_fill_keys(array_keys(self::SOURCE_TYPES), 0),
            'itemSets' => array_fill_keys(array_keys($this->itemSets()), 0),
            'encounters' => array_fill_keys(array_keys($this->raidEncounters()), 0),
            'anySlot' => 0,
            'anyStat' => 0,
            'anySource' => 0,
            'anyItemSet' => 0,
            'hasItemSet' => 0,
            'anyEncounter' => 0,
        ];

        foreach ($dataset['items'] as $item) {
            $sources = $sourcesByItem[$item['id']] ?? [];

            if ($sources === [] || ($filter->class !== null && ! $this->isUsableBy($item, $filter->class, $filter->specs))) {
                continue;
            }

            $sourceTypes = [];
            $encounters = [];
            // All Encounters also lists raid loot no boss drops, such as the lieutenants' BoEs
            $isRaidLoot = false;

            foreach ($sources as $source) {
                if (self::isFromEncounter($source, $filter->encounter)) {
                    $sourceTypes[$source['type']] = true;
                }

                if (in_array($source['type'], self::ENCOUNTER_SOURCE_TYPES, true)) {
                    $isRaidLoot = true;

                    if ($source['encounterId'] !== null) {
                        $encounters[$source['encounterId']] = true;
                    }
                }
            }

            $matchesSlot = $filter->slot === null || $item['slot'] === $filter->slot->value;
            $matchesStats = $this->hasStats($item, $filter->stats);
            $matchesSource = $filter->sources === [] || array_intersect_key($sourceTypes, array_flip($filter->sources)) !== [];
            $matchesItemSet = $this->isInItemSet($item, $filter->itemSet);

            if ($matchesStats && $matchesSource && $matchesItemSet) {
                $counts['anySlot']++;
                $counts['slots'][$item['slot']]++;
            }

            if ($matchesSlot && $matchesSource && $matchesItemSet) {
                $counts['anyStat']++;

                foreach (Stat::SECONDARY_KEYS as $stat) {
                    if ($this->hasStats($item, [...$filter->stats, $stat])) {
                        $counts['stats'][$stat]++;
                    }
                }
            }

            if ($matchesSlot && $matchesStats && $matchesItemSet) {
                $counts['anySource']++;

                foreach (array_keys($sourceTypes) as $type) {
                    $counts['sources'][$type]++;
                }

                if ($isRaidLoot) {
                    $counts['anyEncounter']++;
                }

                foreach (array_keys($encounters) as $encounter) {
                    $counts['encounters'][$encounter]++;
                }
            }

            if ($matchesSlot && $matchesStats && $matchesSource) {
                $counts['anyItemSet']++;

                if ($item['itemSet'] !== null) {
                    $counts['hasItemSet']++;
                    $counts['itemSets'][$item['itemSet']['id']]++;
                }
            }
        }

        return $counts;
    }

    /**
     * Secondary stats from highest to lowest, each with how it compares to the one before it.
     *
     * @param  array<string, int>  $secondaries
     * @return list<array{stat: string, relation: '='|'≈'|'>'|null}>
     */
    public static function rankSecondaries(array $secondaries): array
    {
        arsort($secondaries);

        $ranked = [];
        $previous = null;

        foreach ($secondaries as $stat => $value) {
            $ranked[] = ['stat' => $stat, 'relation' => match (true) {
                $previous === null => null,
                $value === $previous => '=',
                $value >= $previous * self::NEAR_EQUAL_RATIO => '≈',
                default => '>',
            }];
            $previous = $value;
        }

        return $ranked;
    }

    /**
     * Wowhead tooltip query for a search result: its default bonus lists plus the linked rank.
     *
     * @param  array<string, mixed>  $item
     */
    public static function wowheadParams(array $item): ?string
    {
        $rank = $item['rank'];
        $bonusLists = $rank === null ? $item['defaultBonusLists'] : [...$item['defaultBonusLists'], $rank['bonusList']];

        if ($bonusLists === []) {
            return null;
        }

        $params = 'bonus='.implode(':', $bonusLists);

        return $rank === null ? $params : "{$params}&ilvl={$rank['itemLevel']}";
    }

    /**
     * @param  array<string, mixed>  $item
     */
    public static function typeLabel(array $item): string
    {
        if ($item['classId'] === self::ITEM_CLASS_WEAPON) {
            return self::WEAPON_TYPES[$item['subclassId']] ?? 'Weapon';
        }

        // Cloaks are cloth for every class, so the armor type would only suggest otherwise.
        if ($item['slot'] === Slot::Back->value) {
            return '';
        }

        if ($item['inventoryType'] === self::INVENTORY_TYPE_HELD_IN_OFF_HAND) {
            return 'Off-Hand';
        }

        return self::ARMOR_TYPES[$item['subclassId']] ?? '';
    }

    /**
     * @param  array<string, mixed>  $item
     */
    private function matches(array $item, GearFilter $filter): bool
    {
        if ($filter->slot !== null && $item['slot'] !== $filter->slot->value) {
            return false;
        }

        if (! $this->hasStats($item, $filter->stats) || ! $this->isInItemSet($item, $filter->itemSet)) {
            return false;
        }

        return $filter->class === null || $this->isUsableBy($item, $filter->class, $filter->specs);
    }

    /**
     * @param  array<string, mixed>  $item
     * @param  list<string>  $stats
     */
    private function hasStats(array $item, array $stats): bool
    {
        // Crafted items take whichever secondaries the crafter picks, and random-stat drops can roll any.
        return $item['choiceStats'] || array_diff($stats, array_keys($item['secondaries'])) === [];
    }

    /**
     * @param  array<string, mixed>  $source
     */
    private static function isFromEncounter(array $source, ?int $encounter): bool
    {
        return $encounter === null || ! in_array($source['type'], self::ENCOUNTER_SOURCE_TYPES, true) || $source['encounterId'] === $encounter;
    }

    /**
     * @param  array<string, mixed>  $item
     */
    private function isInItemSet(array $item, int|true|null $itemSet): bool
    {
        return match ($itemSet) {
            null => true,
            true => $item['itemSet'] !== null,
            default => ($item['itemSet']['id'] ?? null) === $itemSet,
        };
    }

    /**
     * @param  array<string, mixed>  $item
     * @param  array{id: int, armor: int, specs: array<string, array{id: int, primary: string, weapons: list<int>, shield?: bool, off_hand?: bool}>}  $class
     * @param  list<string>  $specKeys
     */
    public function isUsableBy(array $item, array $class, array $specKeys): bool
    {
        $allowableClass = $item['allowableClass'];

        if ($allowableClass > 0 && ($allowableClass & (1 << ($class['id'] - 1))) === 0) {
            return false;
        }

        if (Slot::from($item['slot'])->isArmor() && $item['subclassId'] !== $class['armor']) {
            return false;
        }

        $specs = $specKeys === [] ? $class['specs'] : array_intersect_key($class['specs'], array_flip($specKeys));

        foreach ($specs as $spec) {
            if ($this->isUsableBySpec($item, $spec)) {
                return true;
            }
        }

        return false;
    }

    /**
     * @param  array<string, mixed>  $item
     * @param  array{id: int, primary: string, weapons: list<int>, shield?: bool, off_hand?: bool}  $spec
     */
    private function isUsableBySpec(array $item, array $spec): bool
    {
        // The override is the loot spec list; it's how primary-less trinkets are limited to Str/Agi specs.
        if ($item['specs'] !== [] && ! in_array($spec['id'], $item['specs'], true)) {
            return false;
        }

        if ($item['primaries'] !== [] && ! in_array($spec['primary'], $item['primaries'], true)) {
            return false;
        }

        return match (true) {
            $item['classId'] === self::ITEM_CLASS_WEAPON => in_array($item['subclassId'], $spec['weapons'], true),
            $item['subclassId'] === self::ARMOR_SUBCLASS_SHIELD => $spec['shield'] ?? false,
            $item['inventoryType'] === self::INVENTORY_TYPE_HELD_IN_OFF_HAND => $spec['off_hand'] ?? false,
            default => true,
        };
    }

    /**
     * The item's top rank on `$track`, or on its reachable track nearest to it; without a track, the
     * item's best rank.
     *
     * @param  array<string, mixed>  $item
     * @return array{bonusList: int, itemLevel: int}|null
     */
    public function rankFor(array $item, ?string $track): ?array
    {
        /** @var array<string, array{bonusList: int, itemLevel: int}> $ranks by upgrade track key */
        $ranks = $item['tracks'];

        if ($ranks === []) {
            return null;
        }

        if ($track === null) {
            return collect($ranks)->sortByDesc('itemLevel')->first();
        }

        $order = array_flip(array_keys($this->tracks()));
        $nearest = collect(array_keys($ranks))->sortBy(fn (string $key): int => abs($order[$key] - $order[$track]))->first();

        return $ranks[$nearest];
    }

    /**
     * @param  array<string, mixed>  $item
     */
    private function statWeight(array $item, GearFilter $filter): int
    {
        return array_sum(array_intersect_key($item['secondaries'], array_flip($filter->stats)));
    }

    /**
     * @return Dataset
     */
    private function dataset(): array
    {
        if ($this->dataset !== null) {
            return $this->dataset;
        }

        if (! File::exists($this->path)) {
            throw new RuntimeException("Gear dataset missing at {$this->path}; run `php artisan gear:import`.");
        }

        return $this->dataset = File::json($this->path, JSON_THROW_ON_ERROR);
    }
}
