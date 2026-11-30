<?php

namespace App\Gear;

final readonly class PtrBuild
{
    public function __construct(
        public string $product,
        public string $version,
        public string $wowheadPath,
    ) {}

    /**
     * The furthest PTR build, as long as its patch is ahead of live.
     *
     * @param  array<string, string>  $builds  wago.tools product => version, including live `wow`
     */
    public static function latest(array $builds): ?self
    {
        $latest = null;

        foreach (config('gear.ptr.products') as $product => $wowheadPath) {
            if (isset($builds[$product]) && ($latest === null || version_compare($builds[$product], $latest->version, '>'))) {
                $latest = new self($product, $builds[$product], $wowheadPath);
            }
        }

        return $latest !== null && self::isPatchAhead($latest->version, $builds['wow']) ? $latest : null;
    }

    /**
     * PTR builds keep climbing on a patch after it goes live, without offering anything live doesn't.
     */
    public static function isPatchAhead(string $build, string $than): bool
    {
        return version_compare(self::patch($build), self::patch($than), '>');
    }

    private static function patch(string $build): string
    {
        return implode('.', array_slice(explode('.', $build), 0, 3));
    }
}
