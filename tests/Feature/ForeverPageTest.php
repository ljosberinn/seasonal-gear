<?php

namespace Tests\Feature;

use Tests\Concerns\UsesForeverDataset;
use Tests\TestCase;

class ForeverPageTest extends TestCase
{
    use UsesForeverDataset;

    protected function setUp(): void
    {
        parent::setUp();

        $this->withoutVite();
    }

    public function test_lists_items_in_slot_tables_by_descending_item_level(): void
    {
        $this->useForeverDataset();

        $this->get(route('forever.index'))
            ->assertOk()
            ->assertSee('1.60.1.71139')
            ->assertSeeInOrder(['>Head</h2>', 'Inquisition Crown', '>Hands</h2>', '>Legs</h2>', 'Dreadnaught Legplates', 'Ghostweave Leggings', '>Finger</h2>', 'Zarmok', 'Minor Channeling Ring', '>Trinket</h2>', '>Off Hand</h2>', '>Ranged</h2>'], false)
            ->assertSee('href="https://www.wowhead.com/forever/item=275000"', false)
            ->assertDontSee('>ID</th>', false)
            ->assertDontSee('Allocation');
    }

    public function test_shows_ratings_as_percentages_at_the_level_cap(): void
    {
        $this->useForeverDataset();

        $this->get(route('forever.index'))
            ->assertOk()
            ->assertSee('+0.5% Hit')
            ->assertSee('+11 Block Value')
            ->assertSee('+5.0% Block')
            ->assertSee('-1.0% Parry')
            ->assertSee('+1.0% Critical Strike');
    }

    public function test_shows_effects_after_the_stats(): void
    {
        $this->useForeverDataset([
            $this->foreverItem(13243, 'Argent Defender', 'off-hand', 14, 4, 6, 62, 0, ['sta' => 11], ['effects' => [
                ['trigger' => 'equip', 'text' => 'Has a chance when struck in combat to increase your chance to block by 18% for 10 sec. (20s cooldown)'],
            ]]),
            $this->foreverItem(18820, 'Talisman of Ephemeral Power', 'trinket', 12, 4, 0, 66, 60, [], ['effects' => [
                ['trigger' => 'use', 'text' => 'Increases damage and healing done by magical spells and effects by up to 175 for 15 sec. (1 Min, 30 Sec Cooldown)'],
            ]]),
        ]);

        $this->get(route('forever.index'))
            ->assertOk()
            ->assertSeeInOrder(['Argent Defender', '+11 Stamina', 'Equip: Has a chance when struck in combat to increase your chance to block by 18% for 10 sec. (20s cooldown)'])
            ->assertSee('Use: Increases damage and healing done by magical spells and effects by up to 175 for 15 sec. (1 Min, 30 Sec Cooldown)');
    }

    public function test_effect_select_groups_categories_by_trigger_with_thresholds_for_values(): void
    {
        $this->useForeverDataset($this->swimmingItems());

        $this->get(route('forever.index'))
            ->assertOk()
            ->assertSee('<option value="">Any Effect (13)</option>', false)
            ->assertSeeInOrder(['<optgroup label="Equip">', 'Swim speed (3)', 'Swim speed ≥ 8% (2)', 'Swim speed ≥ 15% (1)', '<optgroup label="When struck">', 'Damage (1)'], false);
    }

    public function test_effect_filter_keeps_items_with_that_effect(): void
    {
        $this->useForeverDataset($this->swimmingItems());

        $this->get(route('forever.index', ['effect' => 'struck-damage']))
            ->assertOk()
            ->assertSee('Sporid Cape')
            ->assertDontSee('Fishy Boots')
            ->assertDontSee('Zarmok');
    }

    public function test_effect_threshold_keeps_items_with_at_least_that_value_highest_first(): void
    {
        $this->useForeverDataset($this->swimmingItems());

        $this->get(route('forever.index', ['effect' => 'equip-swim-speed:8']))
            ->assertOk()
            ->assertSeeInOrder(['Fishy Boots', 'Damp Boots'])
            ->assertDontSee('Slightly Wet Boots')
            ->assertDontSee('Sporid Cape');
    }

    public function test_bonus_select_offers_any_condition_then_kinds_with_their_conditions(): void
    {
        $this->useForeverDataset($this->conditionalItems());

        $this->get(route('forever.index'))
            ->assertOk()
            ->assertSee('<option value="">Any Conditional Bonus (13)</option>', false)
            ->assertSeeInOrder([
                '<optgroup label="All conditions">', 'Any condition (4)', 'Any condition ≥ 3× (2)', 'Any condition ≥ 4× (1)',
                '<optgroup label="Against target">', 'Any target (3)', 'Any target ≥ 3× (2)', 'Any target ≥ 4× (1)', 'Murlocs (1)', 'Plants (2)', 'Plants ≥ 3× (1)',
                '<optgroup label="In area">', 'Any area (1)', 'Marsh and Swamp (1)',
            ], false)
            ->assertDontSee('<optgroup label="Situational">', false);
    }

    public function test_bonus_filter_keeps_items_with_that_condition_highest_multiplier_first(): void
    {
        $this->useForeverDataset($this->conditionalItems());

        $this->get(route('forever.index', ['bonus' => 'target-plants']))
            ->assertOk()
            ->assertSeeInOrder(['Weed Whacker', 'Everlook Pathcarver'])
            ->assertDontSee('Cursed Murloc Eye')
            ->assertDontSee('Unearthed Barrier');

        $this->get(route('forever.index', ['bonus' => 'area']))
            ->assertOk()
            ->assertSee('Unearthed Barrier')
            ->assertDontSee('Weed Whacker');
    }

    public function test_bonus_threshold_keeps_items_with_at_least_that_multiplier(): void
    {
        $this->useForeverDataset($this->conditionalItems());

        $this->get(route('forever.index', ['bonus' => 'any:3']))
            ->assertOk()
            ->assertSee('Weed Whacker')
            ->assertSee('Cursed Murloc Eye')
            ->assertDontSee('Everlook Pathcarver')
            ->assertDontSee('Unearthed Barrier');
    }

    public function test_class_filter_keeps_the_best_armor_type_and_trainable_weapons(): void
    {
        $this->useForeverDataset();

        $this->get(route('forever.index', ['class' => 'warrior']))
            ->assertOk()
            ->assertSee('Dreadnaught Legplates')
            ->assertSee('Barrier Shield')
            ->assertSee('Zarmok')
            ->assertDontSee('Ghostweave Leggings')
            ->assertDontSee('Nether Force Wand')
            ->assertDontSee('Inquisition Crown');

        $this->get(route('forever.index', ['class' => 'mage']))
            ->assertOk()
            ->assertSee('Ghostweave Leggings')
            ->assertSee('Nether Force Wand')
            ->assertDontSee('Dreadnaught Legplates')
            ->assertDontSee('Barrier Shield');

        $this->get(route('forever.index', ['class' => 'paladin']))
            ->assertOk()
            ->assertSee('Inquisition Crown');
    }

    public function test_stat_filter_requires_every_picked_stat(): void
    {
        $this->useForeverDataset();

        $this->get(route('forever.index', ['stats' => ['block-value', 'hit']]))
            ->assertOk()
            ->assertSee('Zarmok')
            ->assertDontSee('Dreadnaught Legplates')
            ->assertDontSee('Barrier Shield');
    }

    public function test_stat_penalties_do_not_match_the_stat_filter(): void
    {
        $this->useForeverDataset();

        $this->get(route('forever.index', ['stats' => ['parry']]))
            ->assertOk()
            ->assertDontSee('Fletcher')
            ->assertSee('No items match these filters.');
    }

    public function test_preview_describes_the_selection_and_names_the_build(): void
    {
        $this->useForeverDataset();

        $this->get(route('forever.index', ['slot' => 'legs']))
            ->assertOk()
            ->assertSee('<meta property="og:description" content="2 Legs items available in WoW Forever. 1.60.1 (Build 71139)">', false)
            ->assertSee('<meta property="og:image" content="'.asset('logo.jpg').'">', false);

        $this->get(route('forever.index', ['class' => 'warrior', 'stats' => ['hit', 'block-value']]))
            ->assertOk()
            ->assertSee('<meta property="og:description" content="1 item available for Warriors using Hit/Block Value. 1.60.1 (Build 71139)">', false)
            ->assertSee('icons/large/classicon_warrior.jpg', false);
    }

    public function test_slot_filter_shows_only_that_slot(): void
    {
        $this->useForeverDataset();

        $this->get(route('forever.index', ['slot' => 'legs']))
            ->assertOk()
            ->assertSee('Dreadnaught Legplates')
            ->assertDontSee('Zarmok');
    }

    public function test_required_level_range_is_inclusive_and_counts_no_requirement_as_level_one(): void
    {
        $this->useForeverDataset();

        $this->get(route('forever.index', ['min_level' => 40, 'max_level' => 50]))
            ->assertOk()
            ->assertSee('Zarmok')
            ->assertSee('Ghostweave Leggings')
            ->assertDontSee('Dreadnaught Legplates')
            ->assertDontSee('Minor Channeling Ring');

        $this->get(route('forever.index', ['min_level' => 1, 'max_level' => 1]))
            ->assertOk()
            ->assertSee('Minor Channeling Ring')
            ->assertDontSee('Zarmok');
    }

    public function test_item_level_range_is_inclusive(): void
    {
        $this->useForeverDataset();

        $this->get(route('forever.index', ['min_item_level' => 55, 'max_item_level' => 75]))
            ->assertOk()
            ->assertSee('Ghostweave Leggings')
            ->assertSee('Barrier Shield')
            ->assertSee('Styleen')
            ->assertDontSee('Dreadnaught Legplates')
            ->assertDontSee('Zarmok');
    }

    public function test_level_inputs_are_bounded_except_for_the_highest_item_level(): void
    {
        $this->useForeverDataset();

        $content = $this->get(route('forever.index'))->assertOk()->getContent();

        $this->assertMatchesRegularExpression('/<input [^>]*type="number"[^>]*name="max_level" min="1"\s+max="60"\s+value=""/', $content);
        $this->assertMatchesRegularExpression('/<input [^>]*type="number"[^>]*name="max_item_level" min="1"\s+value=""/', $content);

        $this->get(route('forever.index', ['min_item_level' => 0]))
            ->assertSessionHasErrors(['min_item_level' => 'The min item level field must be at least 1.']);

        $this->get(route('forever.index', ['min_item_level' => 1000]))
            ->assertOk()
            ->assertSee('No items match these filters.');
    }

    public function test_level_ranges_can_be_open_ended(): void
    {
        $this->useForeverDataset();

        $this->get(route('forever.index', ['min_item_level' => 85, 'max_item_level' => '']))
            ->assertOk()
            ->assertSee('Dreadnaught Legplates')
            ->assertSee('Inquisition Crown')
            ->assertDontSee('Ghostweave Leggings');

        $this->get(route('forever.index', ['max_level' => 1]))
            ->assertOk()
            ->assertSee('Minor Channeling Ring')
            ->assertDontSee('Zarmok');
    }

    public function test_required_level_bounds_typed_the_wrong_way_round_still_form_a_range(): void
    {
        $this->useForeverDataset();

        $this->get(route('forever.index', ['min_level' => 50, 'max_level' => 40]))
            ->assertOk()
            ->assertSee('Zarmok')
            ->assertSee('Ghostweave Leggings')
            ->assertDontSee('Dreadnaught Legplates');
    }

    public function test_paginates_a_hundred_items_per_page_and_keeps_the_filters(): void
    {
        $this->useForeverDataset(array_map(
            fn (int $index): array => $this->foreverItem(800000 + $index, sprintf('Filler Cloak %03d', $index), 'back', 16, 4, 1, 200 - $index, 10, ['sta' => 1]),
            range(1, 100),
        ));

        $this->get(route('forever.index', ['slot' => 'back']))
            ->assertOk()
            ->assertSee('Filler Cloak 100')
            ->assertDontSee('Page 1 of');

        $this->get(route('forever.index', ['stats' => ['sta']]))
            ->assertOk()
            ->assertSee('Filler Cloak 100')
            ->assertDontSee('Zarmok')
            ->assertSee('Page 1 of 2')
            ->assertSee('stats%5B0%5D=sta&amp;page=2', false);

        $this->get(route('forever.index', ['stats' => ['sta'], 'page' => 2]))
            ->assertOk()
            ->assertSee('Zarmok')
            ->assertDontSee('Filler Cloak');
    }

    public function test_class_cards_show_no_counts(): void
    {
        $this->useForeverDataset();

        $content = $this->get(route('forever.index'))->assertOk()->getContent();

        $this->assertMatchesRegularExpression('#>All</span>\s?</a>#', $content);
        $this->assertMatchesRegularExpression('#>Mage</span>\s?</a>#', $content);
    }

    public function test_colors_main_stats_except_stamina(): void
    {
        $this->useForeverDataset();

        $content = $this->get(route('forever.index'))->assertOk()->getContent();

        $this->assertMatchesRegularExpression('#class="[^"]*text-blue-600[^"]*">\+12 Intellect<#', $content);
        $this->assertMatchesRegularExpression('#class="[^"]*text-amber-800[^"]*">\+23 Strength<#', $content);
        $this->assertMatchesRegularExpression('#class="whitespace-nowrap">\+37 Stamina<#', $content);
    }

    public function test_marks_forever_as_the_current_game_version(): void
    {
        $this->useForeverDataset();

        $content = $this->get(route('forever.index'))->assertOk()->getContent();

        $this->assertMatchesRegularExpression('#href="'.preg_quote(route('forever.index'), '#').'"\s+aria-current="page"#', $content);
    }

    public function test_hides_the_retail_only_statistics_link(): void
    {
        $this->useForeverDataset();

        $this->get(route('forever.index'))
            ->assertOk()
            ->assertDontSee('href="'.route('statistics.index').'"', false);
    }

    public function test_rejects_unknown_filter_values(): void
    {
        $this->useForeverDataset($this->swimmingItems());

        $this->get(route('forever.index', ['class' => 'death-knight']))->assertSessionHasErrors(['class' => 'The selected class is invalid.']);
        $this->get(route('forever.index', ['stats' => ['mastery']]))->assertSessionHasErrors(['stats.0' => 'The selected stats.0 is invalid.']);
        $this->get(route('forever.index', ['slot' => 'tabard']))->assertSessionHasErrors('slot');
        $this->get(route('forever.index', ['min_level' => 0]))->assertSessionHasErrors(['min_level' => 'The min level field must be between 1 and 60.']);
        $this->get(route('forever.index', ['max_level' => 61]))->assertSessionHasErrors('max_level');
        $this->get(route('forever.index', ['effect' => 'equip-flying']))->assertSessionHasErrors('effect');
        $this->get(route('forever.index', ['effect' => 'equip-swim-speed:9']))->assertSessionHasErrors('effect');
        $this->get(route('forever.index', ['bonus' => 'target-murlocs']))->assertSessionHasErrors('bonus');
    }

    /**
     * @return list<array<string, mixed>>
     */
    private function conditionalItems(): array
    {
        $bonus = fn (string $kind, string $condition, float $multiplier): array => ['kind' => $kind, 'condition' => $condition, 'multiplier' => $multiplier];

        return [
            $this->foreverItem(273840, 'Cursed Murloc Eye', 'trinket', 12, 4, 0, 29, 24, [], ['conditionalBonuses' => [$bonus('target', 'Murlocs', 4)]]),
            $this->foreverItem(274270, 'Weed Whacker', 'one-hand', 13, 2, 7, 40, 35, [], ['conditionalBonuses' => [$bonus('target', 'Plants', 3)]]),
            $this->foreverItem(274759, 'Everlook Pathcarver', 'one-hand', 13, 2, 7, 55, 50, [], ['conditionalBonuses' => [$bonus('target', 'Plants', 2)]]),
            $this->foreverItem(286982, 'Unearthed Barrier', 'off-hand', 14, 4, 6, 32, 27, ['sta' => 8], ['conditionalBonuses' => [$bonus('area', 'Marsh and Swamp', 2)]]),
        ];
    }

    /**
     * @return list<array<string, mixed>>
     */
    private function swimmingItems(): array
    {
        return [
            $this->foreverItem(900001, 'Slightly Wet Boots', 'feet', 8, 4, 1, 40, 35, [], ['effectCategories' => ['equip-swim-speed' => 5.0]]),
            $this->foreverItem(900002, 'Damp Boots', 'feet', 8, 4, 1, 50, 45, [], ['effectCategories' => ['equip-run-speed' => 8.0, 'equip-swim-speed' => 8.0]]),
            $this->foreverItem(900003, 'Fishy Boots', 'feet', 8, 4, 1, 30, 25, [], ['effectCategories' => ['equip-swim-speed' => 15.0]]),
            $this->foreverItem(6629, 'Sporid Cape', 'back', 16, 4, 1, 22, 17, ['sta' => 6], ['effectCategories' => ['struck-damage' => null]]),
        ];
    }
}
