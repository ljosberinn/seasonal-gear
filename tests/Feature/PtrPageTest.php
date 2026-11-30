<?php

namespace Tests\Feature;

use Tests\Concerns\UsesGearDataset;
use Tests\TestCase;

/**
 * URLs are built with an explicit game version: URL defaults set by one request stick for the rest of a test.
 */
class PtrPageTest extends TestCase
{
    use UsesGearDataset;

    protected function setUp(): void
    {
        parent::setUp();

        $this->withoutVite();
        $this->useGearDataset();
    }

    public function test_ptr_serves_its_own_dataset(): void
    {
        $this->usePtrDataset();

        $this->get('/ptr')
            ->assertOk()
            ->assertSee('PTR Test Season')
            ->assertSee('12.1.7.71087');

        $this->get('/retail')
            ->assertOk()
            ->assertSee('Test Season')
            ->assertDontSee('PTR Test Season')
            ->assertSee('12.1.5.70961');
    }

    public function test_ptr_serves_class_and_spec_pages(): void
    {
        $this->usePtrDataset();

        $this->get('/ptr/paladin/protection')->assertOk()->assertSee('Protection');
        $this->get('/ptr/statistics')->assertOk()->assertSee('12.1.7.71087');
        $this->get('/ptr/statistics/paladin/protection')->assertOk()->assertSee('Protection')->assertSee('12.1.7.71087');
        $this->get('/ptr/statistics/instances/1320')->assertOk()->assertSee('The Venomous Abyss')->assertSee('12.1.7.71087');
        $this->get('/ptr/nonsense')->assertNotFound();
    }

    public function test_ptr_page_links_stay_on_ptr(): void
    {
        $this->usePtrDataset();

        $this->get('/ptr/paladin')
            ->assertOk()
            ->assertSee('/ptr/paladin/protection', false)
            ->assertSee('action="'.url('/ptr/paladin').'"', false)
            ->assertDontSee('/retail/paladin', false);

        $this->get('/ptr/statistics')
            ->assertOk()
            ->assertSee('/ptr/statistics/paladin/protection', false)
            ->assertSee('/ptr/statistics/instances/1320', false)
            ->assertDontSee('/retail/statistics/', false);
    }

    public function test_unavailable_ptr_redirects_to_the_same_retail_page(): void
    {
        $this->get('/ptr/statistics/mage/frost?slot=head')
            ->assertFound()
            ->assertRedirect('/retail/statistics/mage/frost?slot=head');

        $this->get('/ptr')
            ->assertFound()
            ->assertRedirect('/retail');
    }

    public function test_ptr_on_the_live_patch_redirects(): void
    {
        $this->usePtrDataset('12.1.5.71200');

        $this->get('/ptr/paladin')
            ->assertFound()
            ->assertRedirect('/retail/paladin');
    }

    public function test_ptr_tab_shown_while_ptr_is_ahead(): void
    {
        $this->usePtrDataset();

        $retail = $this->get('/retail')->assertOk()->getContent();
        $this->assertTab($retail, '/retail', 'page');
        $this->assertTab($retail, '/ptr', null);

        $this->assertTab($this->get('/forever')->assertOk()->getContent(), '/ptr', null);

        $ptr = $this->get('/ptr')->assertOk()->getContent();
        $this->assertTab($ptr, '/ptr', 'page');
        $this->assertTab($ptr, '/retail', null);

        $statistics = $this->get('/ptr/statistics')->assertOk()->getContent();
        $this->assertTab($statistics, '/ptr', 'true');
        $this->assertTab($statistics, '/retail', null);
    }

    private function assertTab(string $html, string $path, ?string $current): void
    {
        $this->assertMatchesRegularExpression('~<a href="'.preg_quote(url($path), '~').'"\s+'.($current === null ? '' : 'aria-current="'.$current.'"\s+').'class="flex items-center gap-2~', $html);
    }

    public function test_ptr_tab_keeps_its_label_on_phones(): void
    {
        $this->usePtrDataset();

        $this->get('/ptr')
            ->assertOk()
            ->assertSee('<span class="sr-only sm:not-sr-only">Retail</span>', false)
            ->assertSee('<span class="">PTR</span>', false);
    }

    public function test_ptr_tab_hidden_without_a_ptr_dataset(): void
    {
        $this->get('/retail')->assertOk()->assertDontSee('href="'.url('/ptr').'"', false);
        $this->get('/forever')->assertOk()->assertDontSee('href="'.url('/ptr').'"', false);
    }

    public function test_ptr_tab_hidden_when_its_patch_is_live(): void
    {
        $this->usePtrDataset('12.1.5.71200');

        $this->get('/retail')->assertOk()->assertDontSee('href="'.url('/ptr').'"', false);
    }

    public function test_ptr_item_links_use_the_wowhead_branch(): void
    {
        $this->usePtrDataset();

        $this->get('/ptr')->assertOk()->assertSee('https://www.wowhead.com/ptr/item=268249', false);
        $this->get('/retail')->assertOk()->assertSee('https://www.wowhead.com/item=268249', false);
    }

    public function test_ptr_2_item_links_use_its_wowhead_branch(): void
    {
        $this->usePtrDataset(wowheadPath: 'ptr-2');

        $this->get('/ptr')->assertOk()->assertSee('https://www.wowhead.com/ptr-2/item=268249', false);
    }

    public function test_ptr_titles_are_marked(): void
    {
        $this->usePtrDataset();

        $this->get('/ptr/statistics')
            ->assertOk()
            ->assertSee('<title>Statistics (PTR) · ', false)
            ->assertSee('<meta property="og:title" content="Statistics (PTR)">', false);

        $this->get('/ptr')->assertOk()->assertSee('<title>PTR · ', false);
        $this->get('/retail/statistics')->assertOk()->assertSee('<title>Statistics · ', false);
    }

    public function test_ptr_previews_name_the_ptr_build(): void
    {
        $this->usePtrDataset();

        $this->get('/ptr')
            ->assertOk()
            ->assertSee('<meta property="og:description" content="6 items available in PTR Test Season. 12.1.7 (Build 71087)">', false);
    }

    public function test_unknown_game_versions_are_not_found(): void
    {
        $this->get('/beta')->assertNotFound();
        $this->get('/beta/paladin')->assertNotFound();
    }
}
