<?php

namespace Tests\Feature;

use Illuminate\Http\Request;
use Illuminate\Support\Facades\Route;
use Tests\Concerns\UsesGearDataset;
use Tests\TestCase;

class SitemapTest extends TestCase
{
    use UsesGearDataset;

    protected function setUp(): void
    {
        parent::setUp();

        $this->withoutVite();
        $this->useGearDataset();
    }

    public function test_sitemap_lists_every_page_without_filters(): void
    {
        $response = $this->get(route('sitemap'))
            ->assertOk()
            ->assertHeader('Content-Type', 'application/xml');

        $sitemap = simplexml_load_string($response->getContent());
        $this->assertNotFalse($sitemap);
        $urls = array_map(strval(...), $sitemap->xpath('//*[local-name()="loc"]'));

        $this->assertContains(route('gear.index'), $urls);
        $this->assertContains(route('gear.class', ['class' => 'paladin']), $urls);
        $this->assertContains(route('gear.class', ['class' => 'paladin', 'spec' => 'protection']), $urls);
        $this->assertContains(route('statistics.index'), $urls);
        $this->assertContains(route('statistics.spec', ['class' => 'paladin', 'spec' => 'protection']), $urls);
        $this->assertContains(route('statistics.instance', 1320), $urls);
        $this->assertContains(route('forever.index'), $urls);
        $this->assertSame(array_unique($urls), $urls);
    }

    public function test_sitemap_lists_ptr_pages_while_ptr_is_ahead(): void
    {
        $this->usePtrDataset();

        $urls = $this->sitemapUrls();

        $this->assertContains(url('/ptr'), $urls);
        $this->assertContains(url('/ptr/paladin/protection'), $urls);
        $this->assertContains(url('/ptr/statistics/paladin/protection'), $urls);
        $this->assertContains(url('/ptr/statistics/instances/1320'), $urls);
        $this->assertContains(url('/retail/paladin/protection'), $urls);
        $this->assertSame(array_unique($urls), $urls);
    }

    public function test_sitemap_omits_ptr_without_a_ptr_dataset(): void
    {
        $this->assertEmpty(array_filter($this->sitemapUrls(), fn (string $url): bool => str_contains($url, '/ptr')));
    }

    /**
     * @return list<string>
     */
    private function sitemapUrls(): array
    {
        $sitemap = simplexml_load_string($this->get(route('sitemap'))->assertOk()->getContent());

        return array_map(strval(...), $sitemap->xpath('//*[local-name()="loc"]'));
    }

    public function test_sitemap_urls_are_pages(): void
    {
        $sitemap = simplexml_load_string($this->get(route('sitemap'))->getContent());
        // rendering all of them would double the suite's run time, and URLs of one route only differ in config keys
        $sampleByRoute = collect($sitemap->xpath('//*[local-name()="loc"]'))
            ->map(strval(...))
            ->keyBy(fn (string $url): string => Route::getRoutes()->match(Request::create($url))->getName());

        $this->assertEqualsCanonicalizing(['gear.index', 'gear.class', 'statistics.index', 'statistics.spec', 'statistics.instance', 'forever.index'], $sampleByRoute->keys()->all());

        foreach ($sampleByRoute as $url) {
            $this->get($url)->assertOk();
        }
    }

    public function test_robots_points_crawlers_to_the_sitemap(): void
    {
        $this->get(route('robots'))
            ->assertOk()
            ->assertHeader('Content-Type', 'text/plain; charset=utf-8')
            ->assertSee('Sitemap: '.route('sitemap'), false);
    }
}
