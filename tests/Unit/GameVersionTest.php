<?php

namespace Tests\Unit;

use App\Gear\GameVersion;
use Tests\TestCase;

class GameVersionTest extends TestCase
{
    public function test_ptr_inherits_retail_config_without_overrides(): void
    {
        config(['gear.ptr.season' => [], 'gear.ptr.expansion' => []]);

        $this->assertSame(GameVersion::Retail->season(), GameVersion::Ptr->season());
        $this->assertSame(GameVersion::Retail->expansion(), GameVersion::Ptr->expansion());
    }

    public function test_ptr_overrides_replace_retail_keys_whole(): void
    {
        config([
            'gear.ptr.season' => ['start_time_event' => 9999],
            'gear.ptr.expansion' => ['world' => ['bonus_trees' => [1], 'max_group' => 1]],
        ]);

        $this->assertSame(9999, GameVersion::Ptr->season()['start_time_event']);
        $this->assertSame(config('gear.season.slug'), GameVersion::Ptr->season()['slug']);
        $this->assertSame(['bonus_trees' => [1], 'max_group' => 1], GameVersion::Ptr->expansion()['world']);
        $this->assertSame(config('gear.expansion.delve'), GameVersion::Ptr->expansion()['delve']);
        $this->assertSame(config('gear.season'), GameVersion::Retail->season());
    }

    public function test_versions_read_their_own_data_path(): void
    {
        config(['gear.data_path' => 'retail.json', 'gear.ptr.data_path' => 'ptr.json']);

        $this->assertSame('retail.json', GameVersion::Retail->dataPath());
        $this->assertSame('ptr.json', GameVersion::Ptr->dataPath());
    }
}
