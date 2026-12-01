<?php

namespace Tests\Feature;

use App\Gear\GearStatistics;
use PHPUnit\Framework\Attributes\TestWith;
use Tests\Concerns\UsesGearDataset;
use Tests\TestCase;

class StatisticsPageTest extends TestCase
{
    use UsesGearDataset;

    protected function setUp(): void
    {
        parent::setUp();

        $this->withoutVite();
        $this->useGearDataset();
    }

    public function test_summary_covers_only_raid_tier_set_and_dungeon_items(): void
    {
        $this->get(route('statistics.index'))
            ->assertOk()
            ->assertSeeInOrder(['Haste', 'is the rarest secondary at 17% of items,', 'Critical Strike', 'the most common at 100%.'])
            ->assertSee(route('statistics.spec', ['class' => 'paladin', 'spec' => 'protection']))
            ->assertSee(route('statistics.instance', 1320))
            ->assertSee('Voidscar Arena');

        $overall = $this->app->make(GearStatistics::class)->overall();

        // the delve, world, crafted and catalyst items stay out
        $this->assertSame(7, $overall['profile']['items']);
        $this->assertSame(['raid' => 4, 'tier' => 1, 'dungeon' => 2], $overall['bySource']);
    }

    public function test_summary_lists_raids_by_relevance_before_dungeons_by_name(): void
    {
        $instances = $this->app->make(GearStatistics::class)->instances();

        $this->assertSame(['The Venomous Abyss', 'The Tidebound Grotto', "The Unbinding of Kith'ix", 'The Blinding Vale', 'Voidscar Arena'], array_column($instances, 'name'));

        $this->get(route('statistics.index'))
            ->assertOk()
            ->assertSeeInOrder(array_map(fn (int $id): string => route('statistics.instance', $id), [1320, 1317, 1324, 1309, 1313]));
    }

    public function test_slot_counts_link_to_the_matching_gear(): void
    {
        $allSources = ['raid', 'tier', 'dungeon', 'delve', 'world', 'crafted'];

        $this->get(route('statistics.index'))
            ->assertOk()
            ->assertSee(e(route('gear.class', ['class' => 'paladin', 'spec' => 'protection', 'slot' => 'head'])), false)
            // nothing from season content, so the link opens every source
            ->assertSee(e(route('gear.class', ['class' => 'paladin', 'spec' => 'protection', 'slot' => 'off-hand', 'sources' => $allSources])), false);

        $this->get(route('statistics.spec', ['class' => 'paladin', 'spec' => 'protection']))
            ->assertOk()
            ->assertSee(e(route('gear.class', ['class' => 'paladin', 'spec' => 'protection', 'slot' => 'head'])), false);
    }

    public function test_highlights_name_specs_stats_and_gaps(): void
    {
        $statistics = $this->app->make(GearStatistics::class);
        $highlights = GearStatistics::highlights($statistics->overall(), $statistics->specs(), $statistics->instances());

        $this->assertSame(['rarest' => 'haste', 'rarestShare' => 1 / 6, 'commonest' => 'crit', 'commonestShare' => 1.0], $highlights['stats']);
        // the world-drop two-handers outnumber the delve shield
        $this->assertSame('two-hand', $highlights['gaps']['slot']);
        // no fixture instance has enough rated items to call a lean
        $this->assertArrayNotHasKey('lean', $highlights);

        $this->get(route('statistics.index'))
            ->assertOk()
            ->assertSee('icons/medium/'.$highlights['items']['fewest']['icon'].'.jpg', false)
            ->assertSee('icons/medium/'.$highlights['items']['most']['icon'].'.jpg', false);
    }

    /**
     * @param  array<string, string>  $parameters
     */
    #[TestWith(['statistics.index', []])]
    #[TestWith(['statistics.spec', ['class' => 'paladin', 'spec' => 'protection']])]
    public function test_source_breakdowns_leave_out_the_tier_set_column(string $route, array $parameters): void
    {
        $this->get(route($route, $parameters))
            ->assertOk()
            ->assertSeeInOrder(['<th class="px-2 py-2">Raid</th>', '<th class="px-2 py-2">Dungeon</th>'], false)
            ->assertDontSee('<th class="px-2 py-2">Tier Set</th>', false);
    }

    public function test_coverage_tells_empty_slots_from_unusable_ones(): void
    {
        $specs = collect($this->app->make(GearStatistics::class)->specs())->keyBy(fn (array $spec): string => "{$spec['classKey']}/{$spec['specKey']}");

        // the only shield is a delve drop
        $this->assertSame(0, $specs['paladin/protection']['coverage']['off-hand']);
        $this->assertNull($specs['paladin/retribution']['coverage']['off-hand']);
        $this->assertSame(1, $specs['paladin/retribution']['coverage']['head']);
        // Holy wields one-handers only, so the world-drop Intellect maul isn't a gap for it
        $this->assertNull($specs['paladin/holy']['coverage']['two-hand']);
    }

    public function test_spec_page_breaks_down_slots(): void
    {
        $this->get(route('statistics.spec', ['class' => 'paladin', 'spec' => 'protection']))
            ->assertOk()
            ->assertSee('Protection Paladin')
            ->assertSeeInOrder(['Head', 'Off Hand']);

        $this->get('/retail/statistics/paladin/arcane')->assertNotFound();
        $this->get('/retail/statistics/tinker/arcane')->assertNotFound();
    }

    public function test_previews_describe_the_statistics(): void
    {
        $this->get(route('statistics.index'))
            ->assertOk()
            ->assertSee('spread across 40 specs, slots and secondary stats. Critical Strike is the most common secondary at 100%, Haste the rarest at 17%.', false);

        $this->get(route('statistics.spec', ['class' => 'paladin', 'spec' => 'protection']))
            ->assertOk()
            ->assertSee('content="4 raid, tier set and dungeon items for Protection Paladin.', false)
            ->assertSee('icons/large/ability_paladin_shieldofthetemplar.jpg', false);

        $this->get(route('statistics.instance', 1320))
            ->assertOk()
            ->assertSee('content="5 items from The Venomous Abyss.', false)
            ->assertSee('<meta property="og:image" content="https://wow.zamimg.com/images/wow/icons/large/8039569.jpg">', false);
    }

    public function test_instance_page_counts_tier_pieces_toward_the_raid_in_a_stat_row_of_their_own(): void
    {
        $instance = $this->app->make(GearStatistics::class)->instance(1320);

        $this->assertSame('raid', $instance['type']);
        $this->assertSame(5, $instance['profile']['items']);
        // the tier piece's boss drops nothing else here, so it gets no row
        $this->assertSame(['Vashnik the Malignant', "Ula'tek", 'BoEs via Lieutenants', 'Tier Set'], array_column($instance['encounters'], 'name'));

        $this->get(route('statistics.instance', 1320))
            ->assertOk()
            ->assertSee('Ula&#039;tek', false)
            ->assertSee('icons/medium/8039569.jpg', false);

        $this->get(route('statistics.instance', 999))->assertNotFound();
    }

    public function test_instance_page_lists_the_loot_per_encounter_with_tier_pieces_under_their_token_boss(): void
    {
        $instance = $this->app->make(GearStatistics::class)->instance(1320);

        $this->assertSame(['The Lost Explorers', 'Vashnik the Malignant', "Ula'tek", 'BoEs via Lieutenants'], array_column($instance['loot'], 'name'));
        // by slot within an encounter, each item with the rank its tooltip links
        $this->assertSame([268265, 270175], array_column($instance['loot'][2]['items'], 'id'));
        $this->assertSame(['bonusList' => 13848, 'itemLevel' => 344], $instance['loot'][2]['items'][0]['rank']);

        $this->get(route('statistics.instance', 1320))
            ->assertOk()
            ->assertSeeInOrder(['Armor', 'Loot', 'The Lost Explorers', "Calamitous Echo's Sundered Peaks", 'Vashnik the Malignant', "Vile Alchemist's Band", "Ula'tek", 'Aqirbane Reliquary', "Voracious Heart of Ula'tek", 'BoEs via Lieutenants', "Bound Serpent's Jade Eye"], false)
            ->assertSee('item=268265?bonus=13987:13848&amp;ilvl=344', false)
            ->assertSee(e(route('gear.index', ['set' => 2070, 'sources' => ['raid', 'tier', 'dungeon', 'delve', 'world', 'crafted']])), false);
    }

    public function test_instance_page_shows_boss_icons_beside_encounters_and_their_loot(): void
    {
        $instance = $this->app->make(GearStatistics::class)->instance(1320);

        // tier pieces come from several bosses, so their row has no icon of its own; the lieutenants show their raid's
        $this->assertSame(['inv_121_raid_achievement_alchemist', 'inv_121_raid_achievement_ulatek', '8039569', null], array_column($instance['encounters'], 'icon'));
        $this->assertSame(['inv_121_raid_achievement_tortollans', 'inv_121_raid_achievement_alchemist', 'inv_121_raid_achievement_ulatek', '8039569'], array_column($instance['loot'], 'icon'));

        $this->get(route('statistics.instance', 1320))
            ->assertOk()
            ->assertSeeInOrder([
                'Encounters', 'icons/medium/inv_121_raid_achievement_alchemist.jpg', 'Vashnik the Malignant', 'icons/medium/inv_121_raid_achievement_ulatek.jpg', 'Ula&#039;tek', 'Tier Set',
                'Loot', 'icons/medium/inv_121_raid_achievement_tortollans.jpg', 'The Lost Explorers',
            ], false);
    }

    public function test_dungeon_page_shows_the_dungeon_icon_beside_its_bosses(): void
    {
        $instance = $this->app->make(GearStatistics::class)->instance(1313);

        $this->assertSame(['inv_achievement_dungeon_voidscararena'], array_column($instance['encounters'], 'icon'));
        $this->assertSame(['inv_achievement_dungeon_voidscararena'], array_column($instance['loot'], 'icon'));

        $this->get(route('statistics.instance', 1313))
            ->assertOk()
            ->assertSeeInOrder(['Encounters', 'icons/medium/inv_achievement_dungeon_voidscararena.jpg', 'Taz&#039;Rah', 'Loot', 'icons/medium/inv_achievement_dungeon_voidscararena.jpg', 'Taz&#039;Rah'], false);
    }

    public function test_marks_retail_as_the_game_version_of_the_statistics(): void
    {
        $content = $this->get(route('statistics.index'))->assertOk()->getContent();

        $this->assertMatchesRegularExpression('#href="'.preg_quote(route('gear.index'), '#').'"\s+aria-current="true"#', $content);
        $this->assertMatchesRegularExpression('#href="'.preg_quote(route('statistics.index'), '#').'"\s+aria-current="page"#', $content);
    }
}
