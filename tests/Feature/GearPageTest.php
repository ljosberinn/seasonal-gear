<?php

namespace Tests\Feature;

use App\Gear\GearCatalog;
use App\Gear\GearFilter;
use App\Gear\Slot;
use Tests\Concerns\UsesGearDataset;
use Tests\TestCase;

class GearPageTest extends TestCase
{
    private const array ALL_SOURCES = ['raid', 'tier', 'dungeon', 'delve', 'world', 'crafted'];

    use UsesGearDataset;

    protected function setUp(): void
    {
        parent::setUp();

        $this->withoutVite();
        $this->useGearDataset();
    }

    public function test_defaults_to_raid_tier_set_and_dungeon_sources(): void
    {
        $this->get(route('gear.index'))
            ->assertOk()
            ->assertSee('Test Season')
            ->assertSee('12.1.5.70961')
            ->assertSeeInOrder(['Visor of the Predator', 'Worldroot Canopy'])
            ->assertSee('Vile Alchemist&#039;s Band', false)
            ->assertSee('Calamitous Echo')
            ->assertDontSee('Hasty Helm')
            ->assertDontSee('Greatsword of Testing')
            ->assertDontSee('Martyr');
    }

    public function test_hides_catalyst_items(): void
    {
        $this->get(route('gear.index', ['sources' => array_keys(GearCatalog::SOURCE_TYPES)]))
            ->assertOk()
            ->assertSee('Hasty Helm')
            ->assertDontSee('Catalyzed Cowl');

        $this->get(route('gear.index', ['sources' => ['catalyst']]))->assertSessionHasErrors('sources.0');
    }

    public function test_item_links_carry_the_best_upgrade_rank_by_default(): void
    {
        $this->get(route('gear.index'))
            ->assertOk()
            ->assertSee('wow.zamimg.com/js/tooltips.js', false)
            ->assertSee('item=268249?bonus=12854&amp;ilvl=334', false)
            ->assertSee('data-wowhead="bonus=13987:13848&amp;ilvl=344"', false);
    }

    public function test_upgrade_track_picks_the_linked_rank_or_the_nearest_reachable_track(): void
    {
        $this->get(route('gear.index', ['track' => 'hero', 'sources' => self::ALL_SOURCES]))
            ->assertOk()
            ->assertSee('data-wowhead="bonus=12846&amp;ilvl=321"', false)
            ->assertDontSee('bonus=12854', false)
            ->assertDontSee('bonus=13848', false);

        // Delve gear stops at Hero, so it keeps its Hero rank when Myth is picked.
        $this->get(route('gear.index', ['track' => 'myth', 'sources' => ['delve']]))
            ->assertOk()
            ->assertSee('data-wowhead="bonus=12846&amp;ilvl=321"', false)
            ->assertDontSee('bonus=12854', false);

        $this->get(route('gear.index', ['track' => 'myth']))
            ->assertOk()
            ->assertSee('data-wowhead="bonus=13987:13848&amp;ilvl=344"', false);
    }

    public function test_crafted_item_links_carry_the_crafted_step_of_the_track(): void
    {
        $this->get(route('gear.index', ['sources' => ['crafted']]))
            ->assertOk()
            ->assertSee('data-wowhead="bonus=12497:13751&amp;ilvl=331"', false);

        $this->get(route('gear.index', ['sources' => ['crafted'], 'track' => 'hero']))
            ->assertOk()
            ->assertSee('data-wowhead="bonus=12497:13751&amp;ilvl=318"', false);
    }

    public function test_item_links_keep_default_bonus_lists_on_every_track(): void
    {
        $this->get(route('gear.index', ['track' => 'hero']))
            ->assertOk()
            ->assertSee('data-wowhead="bonus=13987:12846&amp;ilvl=321"', false);
    }

    public function test_orders_by_potential_item_level_before_stat_matches(): void
    {
        $this->get(route('gear.index', ['stats' => ['crit'], 'sources' => self::ALL_SOURCES]))
            ->assertOk()
            ->assertSeeInOrder(['Aqirbane Reliquary', 'Visor of the Predator', 'Hasty Helm']);
    }

    public function test_filters_by_slot_and_all_selected_stats(): void
    {
        $this->get(route('gear.index', ['slot' => 'head', 'stats' => ['mastery', 'crit'], 'sources' => self::ALL_SOURCES]))
            ->assertOk()
            ->assertSee('Visor of the Predator')
            ->assertSee('Worldroot Canopy')
            ->assertSee('Martyr&#039;s Crown', false)
            ->assertDontSee('Vile Alchemist')
            ->assertDontSee('Hasty Helm');
    }

    public function test_filters_by_source_type(): void
    {
        $this->get(route('gear.index', ['sources' => ['raid']]))
            ->assertOk()
            ->assertSee('Vile Alchemist')
            ->assertDontSee('Visor of the Predator')
            ->assertDontSee('Martyr');
    }

    public function test_filters_raid_loot_by_encounter_and_leaves_other_sources_alone(): void
    {
        $this->get(route('gear.index', ['sources' => ['raid'], 'encounter' => 2895]))
            ->assertOk()
            ->assertSee('Aqirbane Reliquary')
            ->assertSee('Voracious Heart')
            ->assertDontSee('Vile Alchemist')
            ->assertSee('<input type="hidden" name="encounter" value="2895">', false);

        $this->get(route('gear.index', ['sources' => ['raid', 'dungeon'], 'encounter' => 2895]))
            ->assertOk()
            ->assertSee('Aqirbane Reliquary')
            ->assertSee('Visor of the Predator')
            ->assertDontSee('Vile Alchemist');
    }

    public function test_picked_boss_narrows_tier_pieces_to_the_ones_its_tokens_make(): void
    {
        $this->get(route('gear.index', ['sources' => ['raid', 'tier'], 'encounter' => 2894]))
            ->assertOk()
            ->assertSee('Calamitous Echo')
            ->assertDontSee('Aqirbane Reliquary');

        $this->get(route('gear.index', ['sources' => ['raid', 'tier'], 'encounter' => 2895]))
            ->assertOk()
            ->assertSee('Aqirbane Reliquary')
            ->assertDontSee('Calamitous Echo');
    }

    public function test_tier_pieces_name_the_boss_that_drops_their_token(): void
    {
        $this->get(route('gear.index', ['sources' => ['tier']]))
            ->assertOk()
            ->assertSeeInOrder(['Calamitous Echo&#039;s Sundered Peaks', 'icons/medium/inv_121_raid_achievement_tortollans.jpg', 'The Lost Explorers', 'The Venomous Abyss'], false);
    }

    public function test_sources_show_the_icon_of_the_boss_they_drop_from(): void
    {
        $this->get(route('gear.index', ['sources' => ['raid']]))
            ->assertOk()
            ->assertSeeInOrder([
                'Vile Alchemist&#039;s Band',
                'icons/medium/inv_121_raid_achievement_alchemist.jpg', 'Vashnik the Malignant', 'The Venomous Abyss',
                'icons/medium/achievement_boss_elitenagamale.jpg', 'Nymrissa Wavecaller', 'The Tidebound Grotto',
            ], false);
    }

    public function test_dungeon_sources_show_the_dungeon_icon(): void
    {
        $this->get(route('gear.index', ['sources' => ['dungeon']]))
            ->assertOk()
            ->assertSeeInOrder(['Visor of the Predator', 'icons/medium/inv_achievement_dungeon_voidscararena.jpg', 'Taz&#039;Rah', 'Voidscar Arena'], false);
    }

    public function test_lieutenant_drops_are_filtered_like_loot_of_a_boss_of_their_raid(): void
    {
        $this->get(route('gear.index', ['sources' => ['raid']]))
            ->assertOk()
            ->assertSeeInOrder(['Bound Serpent&#039;s Jade Eye', 'Random', 'icons/medium/8039569.jpg', 'BoEs via Lieutenants', 'The Venomous Abyss'], false);

        $this->get(route('gear.index', ['sources' => ['raid', 'tier'], 'encounter' => -1320]))
            ->assertOk()
            ->assertSee('Bound Serpent')
            ->assertDontSee('Aqirbane Reliquary')
            ->assertDontSee('Calamitous Echo');

        $this->get(route('gear.index', ['sources' => ['raid'], 'encounter' => 2895]))
            ->assertOk()
            ->assertDontSee('Bound Serpent');
    }

    public function test_only_crafted_items_let_the_player_choose_their_secondaries(): void
    {
        $this->get(route('gear.index', ['sources' => ['crafted']]))
            ->assertOk()
            ->assertSee('Your Choice')
            ->assertDontSee('Random');
    }

    public function test_ignores_the_encounter_without_an_explicit_raid_source(): void
    {
        // unticking every source falls back to the defaults
        $this->get(route('gear.index', ['encounter' => 2895]))
            ->assertOk()
            ->assertSee('Vile Alchemist')
            ->assertDontSee('name="encounter"', false);

        // unticking Raid leaves the boss in the form
        $this->get(route('gear.index', ['sources' => ['dungeon', 'world'], 'encounter' => 2895]))
            ->assertOk()
            ->assertSee('Greatsword of Testing')
            ->assertDontSee('name="encounter"', false);
    }

    public function test_raid_card_offers_every_boss_with_its_icon_by_raid_in_journal_order(): void
    {
        $this->get(route('gear.index', ['sources' => ['dungeon']]))
            ->assertOk()
            ->assertSeeInOrder([
                'href="'.e(route('gear.index', ['sources' => ['raid', 'tier', 'dungeon']])).'"', 'All Encounters',
                // the main raid leads, though it sorts last by name and journal instance ID
                'The Venomous Abyss',
                // a boss whose only loot here is its tier token
                'href="'.e(route('gear.index', ['sources' => ['raid', 'tier'], 'encounter' => 2894])).'"', 'icons/medium/inv_121_raid_achievement_tortollans.jpg', 'The Lost Explorers',
                'href="'.e(route('gear.index', ['sources' => ['raid', 'tier'], 'encounter' => 2882])).'"', 'icons/medium/inv_121_raid_achievement_alchemist.jpg', 'Vashnik the Malignant',
                'href="'.e(route('gear.index', ['sources' => ['raid', 'tier'], 'encounter' => 2895])).'"', 'icons/medium/inv_121_raid_achievement_ulatek.jpg', 'Ula&#039;tek',
                // the lieutenants have no achievement, so they show the raid's icon
                'href="'.e(route('gear.index', ['sources' => ['raid', 'tier'], 'encounter' => -1320])).'"', 'icons/medium/8039569.jpg', 'BoEs via Lieutenants',
                'The Tidebound Grotto',
                'href="'.e(route('gear.index', ['sources' => ['raid', 'tier'], 'encounter' => 2849])).'"', 'icons/medium/achievement_boss_elitenagamale.jpg', 'Nymrissa Wavecaller',
                'The Unbinding of Kith&#039;ix',
                'href="'.e(route('gear.index', ['sources' => ['raid', 'tier'], 'encounter' => 2896])).'"', 'icons/medium/8214194.jpg', 'Kith&#039;ix',
            ], false);
    }

    public function test_raid_order_leads_with_the_raid_dropping_tier_tokens_even_with_fewer_bosses(): void
    {
        $dataset = $this->gearDataset();
        $dataset['sources'] = array_map(fn (array $source): array => $source['type'] === 'tier'
            ? [...$source, 'instanceId' => 1317, 'instance' => 'The Tidebound Grotto', 'encounterId' => 2849, 'encounter' => 'Nymrissa Wavecaller']
            : $source, $dataset['sources']);
        $this->useGearDataset($dataset);

        $raidOrder = $this->app->make(GearCatalog::class)->raidOrder();

        $this->assertSame([1317, 1320, 1324], $raidOrder);
    }

    public function test_raid_order_falls_back_to_the_most_bosses_then_journal_order_without_traced_tier_pieces(): void
    {
        $dataset = $this->gearDataset();
        $dataset['sources'] = array_map(fn (array $source): array => $source['type'] === 'tier'
            ? [...$source, 'instanceId' => null, 'instance' => null, 'encounterId' => null, 'encounter' => null]
            : $source, $dataset['sources']);
        $this->useGearDataset($dataset);

        $raidOrder = $this->app->make(GearCatalog::class)->raidOrder();

        $this->assertSame([1320, 1317, 1324], $raidOrder);
    }

    public function test_bosses_without_an_icon_of_their_own_show_their_instance_icon(): void
    {
        $icons = $this->app->make(GearCatalog::class)->encounterIcons();

        $this->assertSame('inv_121_raid_achievement_ulatek', $icons[2895]);
        $this->assertSame('inv_achievement_dungeon_voidscararena', $icons[2791]);
        // Wowhead had no icon for the boss's own achievement
        $this->assertSame('8039569', $icons[2888]);
        // neither the boss nor its dungeon has one
        $this->assertArrayNotHasKey(2769, $icons);
    }

    public function test_raid_card_names_the_picked_boss_with_its_icon(): void
    {
        $this->get(route('gear.index', ['sources' => ['raid'], 'encounter' => 2895]))
            ->assertOk()
            ->assertSeeInOrder(['icons/medium/inv_121_raid_achievement_ulatek.jpg', 'value="raid"', 'Ula&#039;tek</span>', 'All Encounters'], false);
    }

    public function test_all_sources_replaces_the_picked_boss(): void
    {
        $content = $this->get(route('gear.index', ['sources' => self::ALL_SOURCES, 'encounter' => 2895]))->assertOk()->getContent();

        // an active card would carry aria-current between its href and class
        $this->assertMatchesRegularExpression('/href="'.preg_quote(e(route('gear.index', ['sources' => self::ALL_SOURCES])), '/').'"\s+class="[^"]*">\s*<span class="grow">All Sources</', $content);
    }

    public function test_counts_raid_and_tier_loot_of_the_picked_boss_and_every_boss_against_the_other_groups_filters(): void
    {
        $counts = $this->app->make(GearCatalog::class)->counts(new GearFilter(stats: ['crit'], sources: ['raid', 'tier', 'dungeon'], encounter: 2895));

        $this->assertSame(2, $counts['sources']['raid']);
        $this->assertSame(0, $counts['sources']['tier']);
        $this->assertSame(4, $counts['anyStat']);
        $this->assertSame(10, $counts['anySource']);
        $this->assertSame(5, $counts['anyEncounter']);
        $this->assertSame([2894 => 1, 2882 => 1, 2895 => 2, -1320 => 1, 2849 => 1, 2896 => 1], array_filter($counts['encounters']));
    }

    public function test_counts_each_option_against_the_other_groups_filters(): void
    {
        $counts = $this->app->make(GearCatalog::class)->counts(new GearFilter(slot: Slot::Head, stats: ['crit'], sources: ['dungeon']));

        $this->assertSame(4, $counts['anySource']);
        $this->assertSame(['dungeon' => 2, 'delve' => 1, 'crafted' => 1], array_filter($counts['sources']));
        $this->assertSame(2, $counts['anyStat']);
        $this->assertSame(['crit' => 2, 'mastery' => 2], array_filter($counts['stats']));
        $this->assertSame(2, $counts['anySlot']);
        $this->assertSame(['head' => 2], array_filter($counts['slots']));
    }

    public function test_filters_by_item_set(): void
    {
        $this->get(route('gear.index', ['set' => 'any', 'sources' => self::ALL_SOURCES]))
            ->assertOk()
            ->assertSee('Aqirbane Reliquary')
            ->assertSee('Calamitous Echo')
            ->assertSee('Greatsword of Testing')
            ->assertDontSee('Visor of the Predator');

        $this->get(route('gear.index', ['set' => 2070, 'sources' => self::ALL_SOURCES]))
            ->assertOk()
            ->assertSeeInOrder(['Aqirbane Reliquary', 'Voracious Heart', 'Greatsword of Testing'])
            ->assertDontSee('Calamitous Echo');
    }

    public function test_set_filter_only_offers_sets_with_matching_items(): void
    {
        $this->get(route('gear.index'))
            ->assertOk()
            ->assertSee('Bite of Zul&#039;jan (2)</option>', false)
            ->assertSee('Echo of Calamity (1)</option>', false)
            ->assertDontSee('Catalyzed Regalia');

        // tier is limited to Evokers
        $this->get(route('gear.class', ['class' => 'hunter']))
            ->assertOk()
            ->assertDontSee('Echo of Calamity (0)</option>', false);
    }

    public function test_set_filter_lists_class_restricted_sets_after_the_other_sets(): void
    {
        $this->get(route('gear.index'))
            ->assertOk()
            ->assertSeeInOrder(['<optgroup label="Sets">', 'Bite of Zul&#039;jan (2)', '<optgroup label="Class Sets">', 'Echo of Calamity (1)'], false);

        // the only class set is the Evokers'
        $this->get(route('gear.class', ['class' => 'hunter']))
            ->assertOk()
            ->assertSee('<optgroup label="Sets">', false)
            ->assertDontSee('<optgroup label="Class Sets">', false);
    }

    public function test_set_name_links_to_every_piece_of_the_set(): void
    {
        $setUrl = route('gear.index', ['set' => 2070, 'sources' => self::ALL_SOURCES, 'track' => 'hero']);

        $this->get(route('gear.index', ['slot' => 'neck', 'stats' => ['crit'], 'track' => 'hero']))
            ->assertOk()
            ->assertSee('href="'.e($setUrl).'"', false);

        // the other pieces drop from other bosses
        $this->get(route('gear.index', ['track' => 'hero', 'sources' => ['raid'], 'encounter' => 2895]))
            ->assertOk()
            ->assertSee('href="'.e($setUrl).'"', false);

        $this->get($setUrl)
            ->assertOk()
            ->assertSee('Greatsword of Testing');
    }

    public function test_counts_items_in_sets_against_the_other_groups_filters(): void
    {
        $counts = $this->app->make(GearCatalog::class)->counts(new GearFilter(sources: ['raid', 'world'], itemSet: 2070));

        $this->assertSame(7, $counts['anyItemSet']);
        $this->assertSame(3, $counts['hasItemSet']);
        $this->assertSame([2070 => 3], array_filter($counts['itemSets']));
        $this->assertSame(['raid' => 2, 'world' => 1], array_filter($counts['sources']));
    }

    public function test_class_route_limits_armor_type_and_class_restricted_items(): void
    {
        $this->get(route('gear.class', ['class' => 'evoker']))
            ->assertOk()
            ->assertSee('Calamitous Echo')
            ->assertSee('Vile Alchemist')
            ->assertDontSee('Worldroot Canopy')
            ->assertDontSee('Visor of the Predator');

        $this->get(route('gear.class', ['class' => 'hunter']))
            ->assertOk()
            ->assertDontSee('Calamitous Echo');
    }

    public function test_spec_route_limits_primary_stat_and_weapons(): void
    {
        $this->get(route('gear.class', ['class' => 'paladin', 'spec' => 'retribution', 'sources' => self::ALL_SOURCES]))
            ->assertOk()
            ->assertSee('Visor of the Predator')
            ->assertSee('Greatsword of Testing')
            ->assertDontSee('Staff of Testing')
            ->assertDontSee('Bulwark of Testing');

        $this->get(route('gear.class', ['class' => 'paladin', 'spec' => 'protection', 'sources' => self::ALL_SOURCES]))
            ->assertOk()
            ->assertSee('Bulwark of Testing')
            ->assertDontSee('Greatsword of Testing');
    }

    public function test_spec_route_links_the_spec_on_archon(): void
    {
        $this->get(route('gear.class', ['class' => 'demon-hunter', 'spec' => 'devourer']))
            ->assertOk()
            ->assertSee('https://www.archon.gg/wow/builds/devourer/demon-hunter/mythic-plus/overview/10/all-dungeons/this-week?utm_source=seasonal-gear', false)
            ->assertSee('builds/specs/demonhunter-3.jpg', false)
            ->assertSee('Devourer Demon Hunter</span> players currently use', false);

        $this->get(route('gear.class', ['class' => 'demon-hunter']))
            ->assertOk()
            ->assertDontSee('archon.gg');
    }

    public function test_preview_describes_the_selection(): void
    {
        $this->get(route('gear.index'))
            ->assertOk()
            ->assertSee('<meta property="og:description" content="7 items available in Test Season. 12.1.5 (Build 70961)">', false)
            ->assertSee('<meta property="og:image" content="'.asset('logo.jpg').'">', false);

        $this->get(route('gear.class', ['class' => 'paladin', 'spec' => 'retribution', 'stats' => ['haste', 'vers'], 'sources' => ['world']]))
            ->assertOk()
            ->assertSee('<meta property="og:description" content="1 item available for Retribution Paladin using Haste/Vers from World. 12.1.5 (Build 70961)">', false)
            ->assertSee('<meta property="og:image" content="https://wow.zamimg.com/images/wow/icons/large/spell_holy_auraoflight.jpg">', false);

        $this->get(route('gear.class', ['class' => 'paladin', 'slot' => 'head', 'sources' => self::ALL_SOURCES]))
            ->assertOk()
            ->assertSee('content="2 Head items available for Paladins from all sources."', false)
            ->assertSee('icons/large/classicon_paladin.jpg', false);

        $this->get(route('gear.index', ['set' => 2070]))
            ->assertOk()
            ->assertSee('content="2 items of Bite of Zul&#039;jan available in Test Season."', false);

        $this->get(route('gear.index', ['set' => 'any']))
            ->assertOk()
            ->assertSee('content="3 items with a set bonus available in Test Season."', false);

        $this->get(route('gear.index', ['sources' => ['raid', 'dungeon'], 'encounter' => 2895]))
            ->assertOk()
            ->assertSee('content="4 items available in Test Season from Ula&#039;tek and Dungeon."', false);

        $this->get(route('gear.index', ['sources' => ['raid', 'tier'], 'encounter' => 2894]))
            ->assertOk()
            ->assertSee('content="1 item available in Test Season from The Lost Explorers."', false);

        $this->get(route('gear.index', ['sources' => ['raid', 'tier'], 'encounter' => -1320]))
            ->assertOk()
            ->assertSee('content="1 item available in Test Season from BoEs via Lieutenants."', false);
    }

    public function test_spec_override_limits_items_without_a_primary_stat(): void
    {
        $this->get(route('gear.class', ['class' => 'warrior', 'spec' => 'arms']))
            ->assertOk()
            ->assertSee('Voracious Heart');

        $this->get(route('gear.class', ['class' => 'evoker', 'spec' => 'augmentation']))
            ->assertOk()
            ->assertSee('Vile Alchemist')
            ->assertDontSee('Voracious Heart');
    }

    public function test_marks_embellished_crafted_items(): void
    {
        $this->get(route('gear.index', ['sources' => ['crafted']]))
            ->assertOk()
            ->assertSeeInOrder(['Martyr&#039;s Crown', 'Embellished'], false);

        $this->get(route('gear.index'))
            ->assertOk()
            ->assertDontSee('Embellished');
    }

    public function test_type_column_only_shows_when_it_tells_items_apart(): void
    {
        $this->get(route('gear.index'))
            ->assertOk()
            ->assertSee('>Type</th>', false)
            ->assertSee('1 Socket | On Use');

        $this->get(route('gear.index', ['slot' => 'head']))
            ->assertOk()
            ->assertDontSee('>Type</th>', false)
            ->assertDontSee('>Slot</th>', false);

        // ring, neck and trinket have no armor or weapon type
        $this->get(route('gear.index', ['sources' => ['raid']]))
            ->assertOk()
            ->assertDontSee('>Type</th>', false);
    }

    public function test_collapses_whitespace_between_tags(): void
    {
        $content = $this->get(route('gear.index'))->assertOk()->getContent();

        $this->assertDoesNotMatchRegularExpression('/>\s{2,}</', $content);
    }

    public function test_lists_classes_alphabetically(): void
    {
        $this->get(route('gear.index'))
            ->assertOk()
            ->assertSeeInOrder(['All Classes', 'Death Knight', 'Demon Hunter', 'Druid', 'Evoker', 'Hunter', 'Mage', 'Monk', 'Paladin', 'Priest', 'Rogue', 'Shaman', 'Warlock', 'Warrior']);
    }

    public function test_unknown_class_or_spec_is_not_found(): void
    {
        $this->get('/retail/tinker')->assertNotFound();
        $this->get('/retail/paladin/arcane')->assertNotFound();
    }

    public function test_links_to_the_statistics(): void
    {
        $this->get(route('gear.index'))
            ->assertOk()
            ->assertSee('href="'.route('statistics.index').'"', false);
    }

    public function test_exports_the_listed_items_with_equipment_slots(): void
    {
        $this->assertSame([
            ['id' => 268265, 'name' => 'Aqirbane Reliquary', 'slot' => 'neck', 'max_itemlevel' => 344],
            ['id' => 271638, 'name' => "Bound Serpent's Jade Eye", 'slot' => 'neck', 'max_itemlevel' => 334],
            ['id' => 268249, 'name' => "Vile Alchemist's Band", 'slot' => 'finger', 'max_itemlevel' => 334],
            ['id' => 270175, 'name' => "Voracious Heart of Ula'tek", 'slot' => 'trinket', 'max_itemlevel' => 334],
        ], $this->exportRows(route('gear.index', ['sources' => ['raid']])));

        $this->assertSame(
            ['Greatsword of Testing' => 'main_hand', 'Bulwark of Testing' => 'off_hand'],
            collect($this->exportRows(route('gear.index', ['sources' => self::ALL_SOURCES])))
                ->pluck('slot', 'name')
                ->only(['Greatsword of Testing', 'Bulwark of Testing'])
                ->all(),
        );
    }

    public function test_export_item_level_matches_the_linked_upgrade_rank(): void
    {
        $this->assertSame(
            ['Aqirbane Reliquary' => 321, "Martyr's Crown" => 318],
            collect($this->exportRows(route('gear.index', ['track' => 'hero', 'sources' => self::ALL_SOURCES])))
                ->pluck('max_itemlevel', 'name')
                ->only(['Aqirbane Reliquary', "Martyr's Crown"])
                ->all(),
        );
    }

    public function test_export_is_named_after_the_selection(): void
    {
        $this->get(route('gear.class', ['class' => 'paladin', 'spec' => 'protection']))
            ->assertOk()
            ->assertSee('data-export="seasonal-gear-paladin-protection"', false);
    }

    public function test_hides_the_export_without_items(): void
    {
        $this->get(route('gear.index', ['slot' => 'legs']))
            ->assertOk()
            ->assertSee('No items match these filters.')
            ->assertDontSee('data-export', false);
    }

    public function test_rejects_unknown_filter_values(): void
    {
        $this->get(route('gear.index', ['stats' => ['leech']]))->assertSessionHasErrors('stats.0');
        $this->get(route('gear.index', ['slot' => 'tabard']))->assertSessionHasErrors('slot');
        $this->get(route('gear.index', ['track' => 'explorer']))->assertSessionHasErrors('track');
        $this->get(route('gear.index', ['set' => 9999]))->assertSessionHasErrors('set');
        $this->get(route('gear.index', ['sources' => ['raid'], 'encounter' => 1]))->assertSessionHasErrors('encounter');
    }

    /**
     * @return list<array{id: int, name: string, slot: string, max_itemlevel: ?int}>
     */
    private function exportRows(string $url): array
    {
        $content = $this->get($url)->assertOk()->getContent();

        $this->assertSame(1, preg_match('/<script type="application\/json" data-export-rows>(.*?)<\/script>/s', $content, $matches));

        return json_decode($matches[1], true, flags: JSON_THROW_ON_ERROR);
    }
}
