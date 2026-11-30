<?php

namespace Tests\Unit;

use App\Gear\Slot;
use PHPUnit\Framework\Attributes\DataProvider;
use PHPUnit\Framework\TestCase;

class SlotTest extends TestCase
{
    /**
     * @return array<string, array{string, ?Slot}>
     */
    public static function tokenDescriptions(): array
    {
        return [
            'singular slot name' => ['Create a soulbound set head item appropriate for your class.', Slot::Head],
            'slot name without its plural s' => ['Create a soulbound set hand item appropriate for your class.', Slot::Hands],
            'other verb' => ['Synthesize a soulbound set leg item appropriate for your class.', Slot::Legs],
            'capitalized slot name' => ['Create a soulbound set Shoulder item appropriate for your class.', Slot::Shoulder],
            'not a set token' => ['Returns you to $z. Speak to an Innkeeper in a different place to change your home location.', null],
            'unknown slot name' => ['Create a soulbound set relic item appropriate for your class.', null],
        ];
    }

    #[DataProvider('tokenDescriptions')]
    public function test_reads_the_slot_a_tier_token_makes_from_its_use_spell(string $description, ?Slot $expected): void
    {
        $this->assertSame($expected, Slot::fromSetTokenDescription($description));
    }
}
