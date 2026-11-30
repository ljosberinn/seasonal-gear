<?php

namespace App\Http\Controllers;

use App\Gear\GearCatalogs;
use App\Gear\GearStatistics;
use Illuminate\Http\Response;

class SitemapController extends Controller
{
    /**
     * Filtered gear views are query-string variants of these pages, so only the paths are listed.
     */
    public function sitemap(GearCatalogs $catalogs): Response
    {
        $urls = [];

        foreach ($catalogs->available() as $version) {
            $gameVersion = ['gameVersion' => $version->value];
            $urls[] = route('gear.index', $gameVersion);
            $urls[] = route('statistics.index', $gameVersion);

            foreach (config('classes') as $classKey => $class) {
                $urls[] = route('gear.class', ['class' => $classKey] + $gameVersion);

                foreach (array_keys($class['specs']) as $specKey) {
                    $urls[] = route('gear.class', ['class' => $classKey, 'spec' => $specKey] + $gameVersion);
                    $urls[] = route('statistics.spec', ['class' => $classKey, 'spec' => $specKey] + $gameVersion);
                }
            }

            foreach ((new GearStatistics($catalogs->for($version)))->instances() as $instance) {
                $urls[] = route('statistics.instance', ['instance' => $instance['id']] + $gameVersion);
            }
        }

        $urls[] = route('forever.index');

        return response()->view('sitemap', ['urls' => $urls])->header('Content-Type', 'application/xml');
    }

    /**
     * Served from here rather than public/ because the Sitemap line needs an absolute URL on whichever host serves it.
     */
    public function robots(): Response
    {
        return response("User-agent: *\nDisallow:\n\nSitemap: ".route('sitemap')."\n")->header('Content-Type', 'text/plain');
    }
}
