<?php

namespace App\Providers;

use App\Gear\ForeverCatalog;
use App\Gear\GameVersion;
use App\Gear\GearCatalog;
use App\Gear\GearCatalogs;
use Illuminate\Support\Facades\URL;
use Illuminate\Support\ServiceProvider;

class AppServiceProvider extends ServiceProvider
{
    /**
     * Register any application services.
     */
    public function register(): void
    {
        $this->app->singleton(GearCatalogs::class);
        // ServeGameVersion rebinds this to the requested version's catalog
        $this->app->bind(GearCatalog::class, fn (): GearCatalog => $this->app->make(GearCatalogs::class)->for(GameVersion::Retail));
        $this->app->singleton(ForeverCatalog::class, fn (): ForeverCatalog => new ForeverCatalog((string) config('forever.data_path')));
    }

    /**
     * Bootstrap any application services.
     */
    public function boot(): void
    {
        URL::defaults(['gameVersion' => GameVersion::Retail->value]);
    }
}
