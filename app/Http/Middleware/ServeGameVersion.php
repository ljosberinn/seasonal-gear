<?php

namespace App\Http\Middleware;

use App\Gear\GameVersion;
use App\Gear\GearCatalog;
use App\Gear\GearCatalogs;
use Closure;
use Illuminate\Http\Request;
use Illuminate\Support\Facades\URL;
use Illuminate\Support\Facades\View;
use Illuminate\Support\Str;
use Symfony\Component\HttpFoundation\Response;

/**
 * Serves a gear or statistics route from its game version's dataset, so controllers and everything
 * they resolve stay version-agnostic.
 */
class ServeGameVersion
{
    public function __construct(private readonly GearCatalogs $catalogs) {}

    /**
     * @param  Closure(Request): (Response)  $next
     */
    public function handle(Request $request, Closure $next): Response
    {
        $route = $request->route();
        $version = GameVersion::from($route->parameter('gameVersion'));

        // controllers receive route parameters positionally, so this one would land in $class
        $route->forgetParameter('gameVersion');

        if (! $this->catalogs->isAvailable($version)) {
            // temporary, since the PTR returns with the next patch
            return redirect()->to('/'.GameVersion::Retail->value.Str::after($request->getPathInfo(), '/'.$version->value)
                .($request->getQueryString() === null ? '' : '?'.$request->getQueryString()));
        }

        app()->instance(GearCatalog::class, $this->catalogs->for($version));
        URL::defaults(['gameVersion' => $version->value]);
        View::share('gameVersion', $version);

        return $next($request);
    }
}
