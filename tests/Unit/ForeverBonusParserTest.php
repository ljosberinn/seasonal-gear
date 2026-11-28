<?php

namespace Tests\Unit;

use App\Gear\ForeverBonusParser;
use PHPUnit\Framework\Attributes\DataProvider;
use PHPUnit\Framework\TestCase;

/**
 * Texts are 1.60.1.71139 item effect tooltips.
 */
class ForeverBonusParserTest extends TestCase
{
    /**
     * @param  list<array{string, string, float|null}>  $expected  kind, condition, multiplier
     */
    #[DataProvider('texts')]
    public function test_reads_conditional_multipliers(string $text, array $expected): void
    {
        $this->assertSame(
            array_map(fn (array $bonus): array => ['kind' => $bonus[0], 'condition' => $bonus[1], 'multiplier' => $bonus[2]], $expected),
            (new ForeverBonusParser)->parse($text),
        );
    }

    /**
     * @return array<string, array{string, list<array{string, string, float|null}>}>
     */
    public static function texts(): array
    {
        return [
            'Cursed Murloc Eye' => ['Spells and attacks deal 2 Shadow damage. Deals 4 times as much damage to Murlocs.', [['target', 'Murlocs', 4.0]]],
            'Unearthed Barrier' => ['Deals 6 to 39 Nature damage every time you block. Damage is doubled in swamps.', [['area', 'Marsh and Swamp', 2.0]]],
            'Gloves of Holy Might' => [
                'Has a 15% chance when landing a harmful spell or attack to Smite the target for 101 to 123 Holy damage. Damage is tripled against Undead. (20s cooldown)',
                [['target', 'Undead', 3.0]],
            ],
            'Hammer of Expertise' => [
                'Deal 112 Fire damage. Deals 3 times as much damage to Earth Elementals, Fire Elementals, and Mountain Giants.',
                [['target', 'Earth Elementals', 3.0], ['target', 'Fire Elementals', 3.0], ['target', 'Mountain Giants', 3.0]],
            ],
            'Serpentbane Crown' => [
                'Inflict 89 to 112 Fire damage to your current target. Inflicts 2 times as much damage to Beast and Serpentine targets.',
                [['target', 'Beasts', 2.0], ['target', 'Serpentine', 2.0]],
            ],
            'Fist of Stone (chance on hit)' => [
                'Chance on hit to restore 32 mana. Restores 3 times as much if attacking an Earth Elemental, Golem, or Titan-forged enemy.',
                [['target', 'Earth Elementals', 3.0], ['target', 'Golems', 3.0], ['target', 'Titan-forged', 3.0]],
            ],
            'Fist of Stone (broken multiplier)' => [
                'Restores 32 mana. Restore 32 times as much if attacking an Earth Elementals, Golems, or Titan-forged enermy.',
                [['target', 'Earth Elementals', null], ['target', 'Golems', null], ['target', 'Titan-forged', null]],
            ],
            "Angerforge's Battle Axe" => [
                'Deal 109 Physical damage. Trolls and Orcs take 2 times as much damage and are horrified for 4 sec.',
                [['target', 'Trolls', 2.0], ['target', 'Orcs', 2.0]],
            ],
            "Graverobber's Shovel" => ['+12 Attack Power, doubled against Undead targets.', [['target', 'Undead', 2.0]]],
            'Rune of the Guard Captain' => ['+14 Attack Power. This effect is tripled in Forest and Grassland areas.', [['area', 'Forest and Grassland', 3.0]]],
            'Darkmoon Card: Heroism' => [
                'Sometimes heals bearer of 158 to 238 damage when damaging an enemy in melee. This effect occurs twice as often in Strongholds and Cities.',
                [['area', 'Strongholds and Cities', 2.0]],
            ],
            'Barman Shanker' => [
                'Wounds the target causing them to bleed for 98 damage over 7 sec. Deals 2 times as much damage if applied while behind the target.',
                [['situation', 'If applied while behind the target', 2.0]],
            ],
            'Devilsaur Eye' => [
                'Your next melee or ranged attack within 10 sec will Root the target for 2.5 sec. The duration of this effect is doubled if the target was moving.',
                [['situation', 'If the target was moving', 2.0]],
            ],
            'an unconditional bonus' => ['Grants the wielder 13 Defense and 36 additional Attack Power against Dragonkin for 10 sec.', []],
        ];
    }
}
