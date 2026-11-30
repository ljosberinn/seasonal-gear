<?php

namespace Tests\Unit;

use App\Gear\PtrBuild;
use Tests\TestCase;

class PtrBuildTest extends TestCase
{
    public function test_picks_the_furthest_ptr_product(): void
    {
        $ptr = PtrBuild::latest(['wow' => '12.1.5.70961', 'wowt' => '12.1.7.71087', 'wowxptr' => '12.1.5.70340']);

        $this->assertEquals(new PtrBuild('wowt', '12.1.7.71087', 'ptr'), $ptr);

        $ptr = PtrBuild::latest(['wow' => '12.1.5.70961', 'wowt' => '12.1.7.71087', 'wowxptr' => '12.2.0.72000']);

        $this->assertEquals(new PtrBuild('wowxptr', '12.2.0.72000', 'ptr-2'), $ptr);
    }

    public function test_returns_null_when_no_ptr_patch_is_ahead(): void
    {
        $this->assertNull(PtrBuild::latest(['wow' => '12.1.5.70961', 'wowt' => '12.1.5.71200', 'wowxptr' => '12.1.5.70340']));
        $this->assertNull(PtrBuild::latest(['wow' => '12.1.5.70961']));
    }

    public function test_ignores_missing_ptr_products(): void
    {
        $this->assertEquals(new PtrBuild('wowt', '12.1.7.71087', 'ptr'), PtrBuild::latest(['wow' => '12.1.5.70961', 'wowt' => '12.1.7.71087']));
    }

    public function test_patch_comparison_ignores_the_build_number(): void
    {
        $this->assertFalse(PtrBuild::isPatchAhead('12.2.0.72000', '12.2.0.71900'));
        $this->assertTrue(PtrBuild::isPatchAhead('12.2.0.70000', '12.1.7.71087'));
        $this->assertTrue(PtrBuild::isPatchAhead('12.10.0.1', '12.9.0.1'));
        $this->assertFalse(PtrBuild::isPatchAhead('12.1.5.70340', '12.1.7.71087'));
    }
}
