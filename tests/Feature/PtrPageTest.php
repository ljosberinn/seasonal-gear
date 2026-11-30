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
        $this->get('/ptr/statistics')->assertOk();
        $this->get('/ptr/statistics/paladin/protection')->assertOk()->assertSee('Protection');
        $this->get('/ptr/statistics/instances/1320')->assertOk()->assertSee('The Venomous Abyss');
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

    public function test_unknown_game_versions_are_not_found(): void
    {
        $this->get('/beta')->assertNotFound();
        $this->get('/beta/paladin')->assertNotFound();
    }
}
