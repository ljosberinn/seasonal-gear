<?php

namespace App\Gear;

use Illuminate\Support\Facades\File;
use Illuminate\Support\Str;
use RuntimeException;

/**
 * Read side of the dataset written by `forever:import`.
 *
 * @phpstan-import-type ForeverItem from ForeverResolver
 */
class ForeverCatalog
{
    /** Bonus filter key matching every item with a conditional bonus, see {@see self::bonusKeys()}. */
    public const string ANY_BONUS = 'any';

    private const int ITEM_CLASS_WEAPON = 2;

    private const int ARMOR_SUBCLASS_SHIELD = 6;

    /** Miscellaneous weapons and fishing poles need no weapon skill. */
    private const array UNRESTRICTED_WEAPON_SUBCLASSES = [14, 20];

    /** @var array{build: string, ratingsPerPercent: array<string, float>, items: list<ForeverItem>}|null */
    private ?array $dataset = null;

    /** @var array<string, array{mask: int, armor: int, shield: bool, weapons: array<int, true>}>|null */
    private ?array $proficiencies = null;

    /** @var array<string, list<array{value: string, label: string}>>|null */
    private ?array $effectOptions = null;

    /** @var array<string, list<array{value: string, label: string}>>|null */
    private ?array $bonusOptions = null;

    public function __construct(private readonly string $path) {}

    public function build(): string
    {
        return $this->dataset()['build'];
    }

    /**
     * @return array<string, float>
     */
    public function ratingsPerPercent(): array
    {
        return $this->dataset()['ratingsPerPercent'];
    }

    /**
     * @return list<ForeverItem> grouped by slot in slot order, highest item level first within a slot,
     *                           or highest value first for a picked effect or bonus that has one
     */
    public function search(ForeverFilter $filter): array
    {
        $slotOrder = array_flip(array_column(Slot::cases(), 'value'));
        $results = array_values(array_filter($this->dataset()['items'], fn (array $item): bool => $this->matchesSlot($item, $filter)
            && $this->matchesLevels($item, $filter)
            && $this->hasStats($item, $filter->stats)
            && $this->matchesEffect($item, $filter)
            && $this->matchesBonus($item, $filter)
            && $this->matchesClass($item, $filter->class)));
        $effectValue = fn (array $item): float => $filter->effect === null ? 0 : (float) ($item['effectCategories'][$filter->effect] ?? 0);
        $bonusValue = fn (array $item): float => $filter->bonus === null ? 0 : (float) ($this->bonusKeys($item)[$filter->bonus] ?? 0);

        usort($results, fn (array $a, array $b): int => [$slotOrder[$a['slot']], $effectValue($b), $bonusValue($b), $b['itemLevel'], $a['name']]
            <=> [$slotOrder[$b['slot']], $effectValue($a), $bonusValue($a), $a['itemLevel'], $b['name']]);

        return $results;
    }

    /**
     * Effect filter choices by trigger label: each category the dataset has, followed by one
     * "at least" choice per higher value for categories with a unit.
     *
     * @return array<string, list<array{value: string, label: string}>>
     */
    public function effectOptions(): array
    {
        if ($this->effectOptions !== null) {
            return $this->effectOptions;
        }

        $values = [];

        foreach ($this->dataset()['items'] as $item) {
            foreach ($item['effectCategories'] as $key => $value) {
                $values[$key] ??= [];

                if ($value !== null) {
                    $values[$key][self::formatEffectValue($value)] = $value;
                }
            }
        }

        $categories = array_filter(array_map(ForeverEffectClassifier::parseKey(...), array_combine(array_keys($values), array_keys($values))));
        $triggerOrder = array_flip(array_column(ForeverEffectTrigger::cases(), 'value'));
        $outcomeOrder = array_flip(array_column(ForeverEffectOutcome::cases(), 'value'));
        uasort($categories, fn (array $a, array $b): int => [$triggerOrder[$a[0]->value], $outcomeOrder[$a[1]->value]]
            <=> [$triggerOrder[$b[0]->value], $outcomeOrder[$b[1]->value]]);
        $this->effectOptions = [];

        foreach ($categories as $key => [$trigger, $outcome]) {
            $this->effectOptions[$trigger->label()] = [...$this->effectOptions[$trigger->label()] ?? [], ...self::withThresholds($key, $outcome->label(), $values[$key], fn (string $value): string => "{$value}{$outcome->unit()}")];
        }

        return $this->effectOptions;
    }

    /**
     * @return list<string>
     */
    public function effectOptionValues(): array
    {
        return array_column(array_merge(...array_values($this->effectOptions())), 'value');
    }

    /**
     * Conditional bonus filter choices: any bonus, then by kind its "any" choice followed by each
     * condition alphabetically, each with "at least" choices for its higher multipliers.
     *
     * @return array<string, list<array{value: string, label: string}>>
     */
    public function bonusOptions(): array
    {
        if ($this->bonusOptions !== null) {
            return $this->bonusOptions;
        }

        $values = [];
        $conditions = array_fill_keys(array_column(ForeverBonusKind::cases(), 'value'), []);

        foreach ($this->dataset()['items'] as $item) {
            foreach ($item['conditionalBonuses'] as $bonus) {
                $conditions[$bonus['kind']][self::bonusKey($bonus)] = $bonus['condition'];
            }

            foreach ($this->bonusKeys($item) as $key => $value) {
                $values[$key] ??= [];

                if ($value !== null) {
                    $values[$key][self::formatEffectValue($value)] = $value;
                }
            }
        }

        $formatMultiplier = fn (string $value): string => "{$value}×";
        $this->bonusOptions = [];

        if (isset($values[self::ANY_BONUS])) {
            $this->bonusOptions['All conditions'] = self::withThresholds(self::ANY_BONUS, 'Any condition', $values[self::ANY_BONUS], $formatMultiplier);
        }

        foreach (ForeverBonusKind::cases() as $kind) {
            if ($conditions[$kind->value] === []) {
                continue;
            }

            asort($conditions[$kind->value], SORT_NATURAL | SORT_FLAG_CASE);
            $options = self::withThresholds($kind->value, $kind->anyLabel(), $values[$kind->value], $formatMultiplier);

            foreach ($conditions[$kind->value] as $key => $condition) {
                array_push($options, ...self::withThresholds($key, $condition, $values[$key], $formatMultiplier));
            }

            $this->bonusOptions[$kind->label()] = $options;
        }

        return $this->bonusOptions;
    }

    /**
     * @return list<string>
     */
    public function bonusOptionValues(): array
    {
        return array_column(array_merge(...array_values($this->bonusOptions())), 'value');
    }

    public static function formatEffectValue(float $value): string
    {
        return rtrim(rtrim(number_format($value, 1, '.', ''), '0'), '.');
    }

    /**
     * A choice followed by one "at least" choice per higher value; the lowest value would match the
     * same items as the choice itself.
     *
     * @param  array<string, float>  $values  by formatted value
     * @param  callable(string): string  $format
     * @return list<array{value: string, label: string}>
     */
    private static function withThresholds(string $key, string $label, array $values, callable $format): array
    {
        $options = [['value' => $key, 'label' => $label]];
        asort($values);

        foreach (array_slice(array_keys($values), 1) as $value) {
            $options[] = ['value' => "{$key}:{$value}", 'label' => "{$label} ≥ {$format((string) $value)}"];
        }

        return $options;
    }

    /**
     * Result count per filter option, each counted against the other groups' active filters so it
     * previews what picking that option yields. Stats are AND-ed, so a stat counts items that also
     * have every already picked stat.
     *
     * @return array{slots: array<string, int>, stats: array<string, int>, effects: array<string, int>, bonuses: array<string, int>, anySlot: int, anyStat: int, anyEffect: int, anyBonus: int}
     */
    public function counts(ForeverFilter $filter): array
    {
        $counts = [
            'slots' => array_fill_keys(array_column(Slot::cases(), 'value'), 0),
            'stats' => array_fill_keys(ForeverStat::keys(), 0),
            'effects' => array_fill_keys($this->effectOptionValues(), 0),
            'bonuses' => array_fill_keys($this->bonusOptionValues(), 0),
            'anySlot' => 0,
            'anyStat' => 0,
            'anyEffect' => 0,
            'anyBonus' => 0,
        ];
        $effectThresholds = self::thresholds($this->effectOptionValues());
        $bonusThresholds = self::thresholds($this->bonusOptionValues());

        foreach ($this->dataset()['items'] as $item) {
            if (! $this->matchesLevels($item, $filter) || ! $this->matchesClass($item, $filter->class)) {
                continue;
            }

            $matchesSlot = $this->matchesSlot($item, $filter);
            $matchesStats = $this->hasStats($item, $filter->stats);
            $matchesEffect = $this->matchesEffect($item, $filter);
            $matchesBonus = $this->matchesBonus($item, $filter);

            if ($matchesStats && $matchesEffect && $matchesBonus) {
                $counts['anySlot']++;
                $counts['slots'][$item['slot']]++;
            }

            if (! $matchesSlot) {
                continue;
            }

            if ($matchesEffect && $matchesBonus) {
                $counts['anyStat']++;

                if ($matchesStats) {
                    foreach ($item['stats'] as $stat => $value) {
                        if ($value > 0) {
                            $counts['stats'][$stat]++;
                        }
                    }
                }
            }

            if ($matchesStats && $matchesBonus) {
                $counts['anyEffect']++;
                self::countValues($counts['effects'], $item['effectCategories'], $effectThresholds);
            }

            if ($matchesStats && $matchesEffect) {
                $counts['anyBonus']++;
                self::countValues($counts['bonuses'], $this->bonusKeys($item), $bonusThresholds);
            }
        }

        return $counts;
    }

    /**
     * @param  list<string>  $options
     * @return array<string, array<string, float>> threshold by option, by the key it narrows
     */
    private static function thresholds(array $options): array
    {
        $thresholds = [];

        foreach ($options as $option) {
            if (str_contains($option, ':')) {
                [$key, $value] = explode(':', $option);
                $thresholds[$key][$option] = (float) $value;
            }
        }

        return $thresholds;
    }

    /**
     * @param  array<string, int>  $counts
     * @param  array<string, float|null>  $values  by key
     * @param  array<string, array<string, float>>  $thresholds
     */
    private static function countValues(array &$counts, array $values, array $thresholds): void
    {
        foreach ($values as $key => $value) {
            $counts[$key]++;

            foreach ($thresholds[$key] ?? [] as $option => $threshold) {
                if ($value >= $threshold) {
                    $counts[$option]++;
                }
            }
        }
    }

    /**
     * Whether the class can equip the item, limited to its best armor type the way the retail list is.
     *
     * @param  ForeverItem  $item
     */
    public function isUsableBy(array $item, string $class): bool
    {
        $proficiencies = $this->proficiencies()[$class];
        $allowableClass = $item['allowableClass'];

        if ($allowableClass > 0 && ($allowableClass & $proficiencies['mask']) === 0) {
            return false;
        }

        if ($item['classId'] === self::ITEM_CLASS_WEAPON) {
            return isset($proficiencies['weapons'][$item['subclassId']]);
        }

        if ($item['subclassId'] === self::ARMOR_SUBCLASS_SHIELD) {
            return $proficiencies['shield'];
        }

        return ! Slot::from($item['slot'])->isArmor() || $item['subclassId'] === $proficiencies['armor'];
    }

    /**
     * Resolved once, since filtering and counting run this for every item.
     *
     * @return array<string, array{mask: int, armor: int, shield: bool, weapons: array<int, true>}>
     */
    private function proficiencies(): array
    {
        if ($this->proficiencies !== null) {
            return $this->proficiencies;
        }

        $this->proficiencies = [];

        foreach (config('forever.classes') as $key => $class) {
            $this->proficiencies[$key] = [
                'mask' => 1 << (config("classes.{$key}.id") - 1),
                'armor' => $class['armor'],
                'shield' => $class['shield'],
                'weapons' => array_fill_keys([...$class['weapons'], ...self::UNRESTRICTED_WEAPON_SUBCLASSES], true),
            ];
        }

        return $this->proficiencies;
    }

    /**
     * @param  ForeverItem  $item
     */
    private function matchesClass(array $item, ?string $class): bool
    {
        return $class === null || $this->isUsableBy($item, $class);
    }

    /**
     * @param  ForeverItem  $item
     */
    private function matchesSlot(array $item, ForeverFilter $filter): bool
    {
        return $filter->slot === null || $item['slot'] === $filter->slot->value;
    }

    /**
     * @param  ForeverItem  $item
     */
    private function matchesLevels(array $item, ForeverFilter $filter): bool
    {
        // Items without a requirement are wearable from level 1.
        $level = max(1, $item['requiredLevel']);

        return ($filter->minLevel === null || $level >= $filter->minLevel)
            && ($filter->maxLevel === null || $level <= $filter->maxLevel)
            && ($filter->minItemLevel === null || $item['itemLevel'] >= $filter->minItemLevel)
            && ($filter->maxItemLevel === null || $item['itemLevel'] <= $filter->maxItemLevel);
    }

    /**
     * @param  ForeverItem  $item
     */
    private function matchesEffect(array $item, ForeverFilter $filter): bool
    {
        if ($filter->effect === null) {
            return true;
        }

        if (! array_key_exists($filter->effect, $item['effectCategories'])) {
            return false;
        }

        return $filter->minEffectValue === null || ($item['effectCategories'][$filter->effect] ?? 0) >= $filter->minEffectValue;
    }

    /**
     * @param  ForeverItem  $item
     */
    private function matchesBonus(array $item, ForeverFilter $filter): bool
    {
        if ($filter->bonus === null) {
            return true;
        }

        $values = $this->bonusKeys($item);

        if (! array_key_exists($filter->bonus, $values)) {
            return false;
        }

        return $filter->minBonusMultiplier === null || ($values[$filter->bonus] ?? 0) >= $filter->minBonusMultiplier;
    }

    /**
     * Bonus filter keys the item matches, with its highest multiplier for each: {@see self::ANY_BONUS},
     * the bonus kind, and the kind with its condition, e.g. `target-earth-elementals`.
     *
     * @param  ForeverItem  $item
     * @return array<string, float|null>
     */
    private function bonusKeys(array $item): array
    {
        $values = [];

        foreach ($item['conditionalBonuses'] as $bonus) {
            foreach ([self::ANY_BONUS, $bonus['kind'], self::bonusKey($bonus)] as $key) {
                $previous = $values[$key] ?? null;
                $values[$key] = $bonus['multiplier'] === null ? $previous : max($previous ?? $bonus['multiplier'], $bonus['multiplier']);
            }
        }

        return $values;
    }

    /**
     * @param  array{kind: string, condition: string}  $bonus
     */
    private static function bonusKey(array $bonus): string
    {
        return $bonus['kind'].'-'.Str::slug($bonus['condition']);
    }

    /**
     * Penalties such as Fletcher's Gloves' negative Parry don't count as having the stat.
     *
     * @param  ForeverItem  $item
     * @param  list<string>  $stats
     */
    private function hasStats(array $item, array $stats): bool
    {
        foreach ($stats as $stat) {
            if (($item['stats'][$stat] ?? 0) <= 0) {
                return false;
            }
        }

        return true;
    }

    /**
     * @return array{build: string, ratingsPerPercent: array<string, float>, items: list<ForeverItem>}
     */
    private function dataset(): array
    {
        if ($this->dataset !== null) {
            return $this->dataset;
        }

        if (! File::exists($this->path)) {
            throw new RuntimeException("Forever dataset missing at {$this->path}; run `php artisan forever:import`.");
        }

        return $this->dataset = File::json($this->path, JSON_THROW_ON_ERROR);
    }
}
