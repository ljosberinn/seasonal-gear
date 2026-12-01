<?php

namespace Tests\Concerns;

use Illuminate\Support\Facades\File;

/**
 * Points the catalog at a small fixture dataset, deleted again after the test.
 */
trait UsesGearDataset
{
    /**
     * @param  array<string, mixed>|null  $dataset  in place of `gearDataset()`, for tests that need a variation of it
     */
    protected function useGearDataset(?array $dataset = null): void
    {
        $path = tempnam(sys_get_temp_dir(), 'gear');
        File::put($path, json_encode($dataset ?? $this->gearDataset()));
        // the committed PTR dataset would otherwise decide whether PTR pages exist
        config(['gear.data_path' => $path, 'gear.ptr.data_path' => $path.'-missing-ptr']);
        $this->beforeApplicationDestroyed(fn () => File::delete($path));
    }

    protected function usePtrDataset(string $build = '12.1.7.71087', string $wowheadPath = 'ptr'): void
    {
        $path = tempnam(sys_get_temp_dir(), 'ptr');
        $dataset = ['build' => $build, 'wowheadPath' => $wowheadPath, 'season' => ['slug' => 'ptr-test', 'name' => 'PTR Test Season']] + $this->gearDataset();
        File::put($path, json_encode($dataset));
        config(['gear.ptr.data_path' => $path]);
        $this->beforeApplicationDestroyed(fn () => File::delete($path));
    }

    /**
     * @return array<string, mixed>
     */
    private function gearDataset(): array
    {
        $hero = ['bonusList' => 12846, 'itemLevel' => 321];
        $myth = ['bonusList' => 12854, 'itemLevel' => 334];
        $heroOnly = ['itemLevel' => 321, 'tracks' => ['hero' => $hero]];
        $biteOfZuljan = ['itemSet' => ['id' => 2070, 'name' => "Bite of Zul'jan"]];
        $item = fn (int $id, string $name, string $slot, int $inventoryType, int $classId, int $subclassId, array $primaries, array $secondaries, array $extra = []): array => [
            'id' => $id, 'name' => $name, 'slot' => $slot, 'inventoryType' => $inventoryType, 'classId' => $classId,
            'subclassId' => $subclassId, 'quality' => 4, 'allowableClass' => -1, 'specs' => [], 'primaries' => $primaries,
            'secondaries' => $secondaries, 'choiceStats' => false, 'itemLevel' => 334, 'tracks' => ['hero' => $hero, 'myth' => $myth],
            'defaultBonusLists' => [], 'stats' => ['sta' => 1000] + $secondaries, 'sockets' => 0, 'onUse' => false, 'onEquip' => false, 'embellished' => false, 'itemSet' => null,
            ...$extra,
        ];
        $instanceIds = ['The Venomous Abyss' => 1320, 'The Tidebound Grotto' => 1317, "The Unbinding of Kith'ix" => 1324, 'Voidscar Arena' => 1313, 'The Blinding Vale' => 1309];
        $encounterIds = ['The Lost Explorers' => 2894, 'Vashnik the Malignant' => 2882, "Ula'tek" => 2895, 'Nymrissa Wavecaller' => 2849, "Kith'ix" => 2896, 'BoEs via Lieutenants' => -1320, "Taz'Rah" => 2791, 'Lightblossom Trinity' => 2769];
        $source = fn (int $itemId, string $type, ?string $instance = null, ?string $encounter = null): array => [
            'itemId' => $itemId, 'type' => $type, 'instanceId' => $instance === null ? null : $instanceIds[$instance], 'instance' => $instance,
            'encounterId' => $encounter === null ? null : $encounterIds[$encounter], 'encounter' => $encounter, 'itemLevel' => 334,
        ];

        return [
            'build' => '12.1.5.70961',
            'season' => ['slug' => 'test', 'name' => 'Test Season'],
            'instances' => [
                // the Ula'tek items come first in the item and source lists, so only the journal order puts Vashnik first
                1320 => ['name' => 'The Venomous Abyss', 'achievementId' => 63521, 'icon' => '8039569', 'encounters' => [2888, 2874, 2894, 2882, 2871, 2887, 2883, 2895, -1320]],
                1317 => ['name' => 'The Tidebound Grotto', 'achievementId' => 63681, 'icon' => 'achievement_boss_elitenagamale', 'encounters' => [2849]],
                1324 => ['name' => "The Unbinding of Kith'ix", 'achievementId' => 63692, 'icon' => '8214194', 'encounters' => [2896]],
                1313 => ['name' => 'Voidscar Arena', 'achievementId' => 61508, 'icon' => 'inv_achievement_dungeon_voidscararena', 'encounters' => [2791]],
                1309 => ['name' => 'The Blinding Vale', 'achievementId' => null, 'icon' => null, 'encounters' => [2769]],
            ],
            'encounters' => [
                2849 => ['achievementId' => 63682, 'icon' => 'achievement_boss_elitenagamale'],
                2882 => ['achievementId' => 63526, 'icon' => 'inv_121_raid_achievement_alchemist'],
                2894 => ['achievementId' => 63525, 'icon' => 'inv_121_raid_achievement_tortollans'],
                2895 => ['achievementId' => 63476, 'icon' => 'inv_121_raid_achievement_ulatek'],
                2896 => ['achievementId' => 63694, 'icon' => '8214194'],
                // Wowhead had no icon for it
                2888 => ['achievementId' => 63523, 'icon' => null],
            ],
            'tracks' => ['champion' => 'Champion', 'hero' => 'Hero', 'myth' => 'Myth'],
            'items' => [
                $item(268265, 'Aqirbane Reliquary', 'neck', 2, 4, 0, [], ['crit' => 3000, 'haste' => 3000], ['itemLevel' => 344, 'tracks' => ['hero' => $hero, 'myth' => ['bonusList' => 13848, 'itemLevel' => 344]], 'defaultBonusLists' => [13987], ...$biteOfZuljan]),
                $item(268249, "Vile Alchemist's Band", 'finger', 11, 4, 0, [], ['mastery' => 14350, 'crit' => 3150]),
                $item(251229, 'Visor of the Predator', 'head', 1, 4, 4, ['str', 'int'], ['crit' => 4550, 'mastery' => 2450]),
                $item(251199, 'Worldroot Canopy', 'head', 1, 4, 1, ['int'], ['mastery' => 3500, 'crit' => 3500]),
                $item(900001, 'Hasty Helm', 'head', 1, 4, 4, ['str'], ['haste' => 4000, 'crit' => 3000], $heroOnly),
                $item(271499, "Calamitous Echo's Sundered Peaks", 'shoulder', 3, 4, 3, ['agi', 'int'], ['crit' => 4846, 'vers' => 2154], ['allowableClass' => 4096, 'itemSet' => ['id' => 2058, 'name' => 'Echo of Calamity']]),
                // listed after the tier piece, so only the raid's encounter order puts its loot group first
                $item(271638, "Bound Serpent's Jade Eye", 'neck', 2, 4, 0, [], [], ['choiceStats' => true]),
                $item(239652, "Martyr's Crown", 'head', 1, 4, 1, ['int'], [], ['choiceStats' => true, 'embellished' => true, 'itemLevel' => 331, 'tracks' => ['hero' => ['bonusList' => 13751, 'itemLevel' => 318], 'myth' => ['bonusList' => 13751, 'itemLevel' => 331]], 'defaultBonusLists' => [12497]]),
                $item(900002, 'Greatsword of Testing', 'two-hand', 17, 2, 8, ['str'], ['haste' => 3500, 'vers' => 3500], $biteOfZuljan),
                $item(900003, 'Staff of Testing', 'two-hand', 17, 2, 10, ['int'], ['haste' => 3500, 'vers' => 3500]),
                $item(900006, 'Maul of Testing', 'two-hand', 17, 2, 5, ['int'], ['crit' => 3500, 'vers' => 3500]),
                $item(900004, 'Bulwark of Testing', 'off-hand', 14, 4, 6, ['str'], ['haste' => 3500, 'vers' => 3500], $heroOnly),
                $item(270175, "Voracious Heart of Ula'tek", 'trinket', 12, 4, 0, [], ['crit' => 6666], ['specs' => [71, 72, 73, 103, 577], 'sockets' => 1, 'onUse' => true, ...$biteOfZuljan]),
                $item(900005, 'Catalyzed Cowl', 'head', 1, 4, 4, ['str'], ['haste' => 3500, 'crit' => 3500], ['itemSet' => ['id' => 9999, 'name' => 'Catalyzed Regalia']]),
            ],
            'sources' => [
                $source(268265, 'raid', 'The Venomous Abyss', "Ula'tek"),
                $source(270175, 'raid', 'The Venomous Abyss', "Ula'tek"),
                $source(268249, 'raid', 'The Venomous Abyss', 'Vashnik the Malignant'),
                // the smaller raids reuse items of the main one, so item counts stay the same
                $source(268249, 'raid', 'The Tidebound Grotto', 'Nymrissa Wavecaller'),
                $source(270175, 'raid', "The Unbinding of Kith'ix", "Kith'ix"),
                $source(251229, 'dungeon', 'Voidscar Arena', "Taz'Rah"),
                $source(251199, 'dungeon', 'The Blinding Vale', 'Lightblossom Trinity'),
                $source(900001, 'delve'),
                // the boss drops only the token in this fixture
                $source(271499, 'tier', 'The Venomous Abyss', 'The Lost Explorers'),
                $source(271638, 'raid', 'The Venomous Abyss', 'BoEs via Lieutenants'),
                $source(239652, 'crafted'),
                $source(900002, 'world'),
                $source(900003, 'world'),
                $source(900006, 'world'),
                $source(900004, 'delve'),
                $source(900005, 'catalyst', 'The Venomous Abyss'),
            ],
        ];
    }
}
