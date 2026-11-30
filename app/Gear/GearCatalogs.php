<?php

namespace App\Gear;

use Illuminate\Support\Facades\File;

class GearCatalogs
{
    /** @var array<string, GearCatalog> */
    private array $catalogs = [];

    public function for(GameVersion $version): GearCatalog
    {
        return $this->catalogs[$version->value] ??= new GearCatalog($version->dataPath());
    }

    /**
     * PTR stays hidden unless its dataset is a patch ahead of Retail's, which also covers a stale
     * `ptr.json` left behind after the patch went live.
     */
    public function isAvailable(GameVersion $version): bool
    {
        return $version === GameVersion::Retail || (File::exists($version->dataPath())
            && PtrBuild::isPatchAhead($this->for($version)->meta()['build'], $this->for(GameVersion::Retail)->meta()['build']));
    }

    /**
     * @return list<GameVersion>
     */
    public function available(): array
    {
        return array_values(array_filter(GameVersion::cases(), $this->isAvailable(...)));
    }
}
