<?php

namespace App\Gear;

/**
 * Reads conditional multipliers such as "Deals 4 times as much damage to Murlocs" or "This effect is
 * doubled in Strongholds and Cities" from tooltip text. Unlike effect categories, this goes by wording:
 * the conditions are handled server-side, so the client data only ever has them in the description.
 *
 * @phpstan-type ForeverBonus array{kind: string, condition: string, multiplier: float|null}
 */
class ForeverBonusParser
{
    /** Higher multipliers are tooltip bugs, like Fist of Stone's `$s2` falling back to its mana. */
    private const int MAX_MULTIPLIER = 10;

    private const array WORD_MULTIPLIERS = ['doubled' => 2, 'tripled' => 3, 'twice' => 2];

    /** Conditions spelled differently on different items. */
    private const array CONDITION_ALIASES = [
        'Beast' => 'Beasts',
        'Earth Elemental' => 'Earth Elementals',
        'Golem' => 'Golems',
        'Swamps' => 'Marsh and Swamp',
    ];

    /**
     * @return list<ForeverBonus>
     */
    public function parse(string $text): array
    {
        $bonuses = [];

        foreach (preg_split('/(?<=\.)\s+/', $text) as $sentence) {
            if (! preg_match('/\b(\d+) times as (?:much|often)\b|\b(doubled|tripled|twice)\b/i', $sentence, $match, PREG_OFFSET_CAPTURE)) {
                continue;
            }

            $multiplier = (float) ($match[1][0] !== '' ? $match[1][0] : self::WORD_MULTIPLIERS[strtolower($match[2][0])]);
            $before = substr($sentence, 0, $match[0][1]);
            $after = rtrim(substr($sentence, $match[0][1] + strlen($match[0][0])), '.');

            foreach ($this->conditions($before, $after) as [$kind, $condition]) {
                $bonuses[] = [
                    'kind' => $kind->value,
                    'condition' => $condition,
                    'multiplier' => $multiplier > self::MAX_MULTIPLIER ? null : $multiplier,
                ];
            }
        }

        return $bonuses;
    }

    /**
     * @return list<array{ForeverBonusKind, string}>
     */
    private function conditions(string $before, string $after): array
    {
        [$kind, $phrase] = match (true) {
            (bool) preg_match('/\bif attacking an? (.+)$/', $after, $match) => [ForeverBonusKind::Target, $match[1]],
            (bool) preg_match('/\b(?:to|against) (.+)$/', $after, $match) => [ForeverBonusKind::Target, $match[1]],
            (bool) preg_match('/\bin (.+)$/', $after, $match) => [ForeverBonusKind::Area, $match[1]],
            (bool) preg_match('/\bif (.+)$/', $after, $match) => [ForeverBonusKind::Situation, $match[1]],
            // "Trolls and Orcs take 2 times as much damage"
            (bool) preg_match('/^(.+) take $/', $before, $match) => [ForeverBonusKind::Target, $match[1]],
            default => [null, null],
        };

        return match ($kind) {
            ForeverBonusKind::Target => array_map(
                fn (string $target): array => [$kind, $this->normalize($target)],
                preg_split('/,? (?:and|or) |, /', preg_replace('/ (?:enemies|enemy|enermy|targets|units)$/', '', $phrase)),
            ),
            ForeverBonusKind::Area => [[$kind, $this->normalize(preg_replace('/ areas$/', '', $phrase))]],
            ForeverBonusKind::Situation => [[$kind, "If {$phrase}"]],
            null => [],
        };
    }

    private function normalize(string $condition): string
    {
        $condition = ucfirst($condition);

        return self::CONDITION_ALIASES[$condition] ?? $condition;
    }
}
