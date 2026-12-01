<?php

namespace App\Console\Commands;

use App\Console\Commands\Concerns\ManagesWagoExports;
use App\Gear\Db2Directory;
use App\Gear\GameVersion;
use App\Gear\PtrBuild;
use App\Gear\SeasonResolver;
use App\Gear\WagoClient;
use App\Gear\WowheadClient;
use Illuminate\Console\Attributes\Description;
use Illuminate\Console\Attributes\Signature;
use Illuminate\Console\Command;
use Illuminate\Support\Facades\File;

#[Signature('gear:import
    {--build= : Game build to import; defaults to the latest live build on wago.tools}
    {--from= : Directory with previously downloaded exports; skips downloading}
    {--keep : Keep the downloaded exports and print their location}
    {--force : Write the dataset even when it already has the build and its current hotfixes}
    {--ptr : Import the PTR dataset from whichever of wowt and wowxptr is furthest ahead; removes it when neither is ahead of live}
    {--output= : Where to write the dataset; defaults to config(gear.data_path), or config(gear.ptr.data_path) with --ptr}')]
#[Description('Download DB2 tables from wago.tools and write the current season item dataset')]
class ImportGear extends Command
{
    use ManagesWagoExports;

    /**
     * Source types the dataset must contain; a missing one means the season config or DB2 drifted.
     */
    private const array REQUIRED_SOURCE_TYPES = ['raid', 'dungeon', 'tier', 'catalyst', 'delve', 'world', 'crafted'];

    public function handle(WagoClient $wago, WowheadClient $wowhead): int
    {
        $gameVersion = $this->option('ptr') ? GameVersion::Ptr : GameVersion::Retail;
        $output = $this->option('output') ?: $gameVersion->dataPath();
        $ptr = null;

        if ($gameVersion === GameVersion::Ptr) {
            $ptr = $this->ptrBuild($wago);

            if ($ptr === null) {
                File::delete($output);

                return self::SUCCESS;
            }
        }

        $build = $ptr->version ?? ($this->option('build') ?: $wago->latestLiveBuild());
        $directory = $this->option('from') ?: storage_path('app/private/db2/'.($ptr === null ? '' : $ptr->product.'-').$build);

        if (! $this->option('from')) {
            $this->components->task("Downloading DB2 exports for {$build}", fn () => $wago->download($build, $directory));

            if (! $this->option('force') && $this->isUpToDate($output, $build, (new Db2Directory($directory))->hotfixes())) {
                $this->components->info("Dataset already has build {$build} and its current hotfixes.");
                $this->discardExports($directory);

                return self::SUCCESS;
            }
        }

        $dataset = null;

        $this->components->task('Resolving season items', function () use ($build, $directory, $gameVersion, &$dataset): void {
            $resolver = new SeasonResolver(new Db2Directory($directory), $gameVersion->season(), $gameVersion->expansion());
            $dataset = $resolver->resolve($build);
        });

        if ($ptr !== null) {
            $dataset['wowheadPath'] = $ptr->wowheadPath;
        }

        $this->components->task('Resolving instance and boss icons on Wowhead', function () use ($wowhead, &$dataset): void {
            $icons = $wowhead->achievementIcons(array_values(array_filter([
                ...array_column($dataset['instances'], 'achievementId'),
                ...array_column($dataset['encounters'], 'achievementId'),
            ])));

            foreach ($dataset['instances'] as &$instance) {
                $instance['icon'] = $instance['achievementId'] === null ? null : $icons[$instance['achievementId']] ?? null;
            }

            unset($instance);

            foreach ($dataset['encounters'] as &$encounter) {
                $encounter['icon'] = $icons[$encounter['achievementId']] ?? null;
            }
        });

        $counts = array_count_values(array_column($dataset['sources'], 'type'));
        ksort($counts);
        $this->table(['Source', 'Entries'], collect($counts)->map(fn (int $count, string $type): array => [$type, $count])->values());
        $this->line(count($dataset['items']).' items');

        $missing = array_diff(self::REQUIRED_SOURCE_TYPES, array_keys($counts));

        if ($missing !== []) {
            $this->components->error('No items for source types: '.implode(', ', $missing));

            return self::FAILURE;
        }

        $untracedTierPieces = collect($dataset['sources'])->where('type', 'tier')->whereNull('encounterId')->count();

        if ($untracedTierPieces > 0) {
            // tokens are matched by the slot named in their use spell's text, which a reword breaks
            $this->components->warn("{$untracedTierPieces} tier pieces match no token, so they name no boss.");
        }

        $iconlessBosses = collect($dataset['sources'])
            ->where('type', 'raid')
            // the lieutenants' pseudo-encounter has a negative ID and no achievement
            ->where('encounterId', '>', 0)
            ->pluck('encounter', 'encounterId')
            ->diffKeys(collect($dataset['encounters'])->whereNotNull('icon'));

        if ($iconlessBosses->isNotEmpty()) {
            // bosses are matched to their achievement by its "Mythic: <boss>" title, which a rename breaks
            $this->components->warn('Raid bosses without an icon: '.$iconlessBosses->sort()->implode(', '));
        }

        $this->writeDataset($output, $dataset);

        if (! $this->option('from')) {
            $this->discardExports($directory);
        }

        return self::SUCCESS;
    }

    /**
     * An explicit build skips the ahead-of-live check, so a PTR build can be re-imported after its patch shipped.
     */
    private function ptrBuild(WagoClient $wago): ?PtrBuild
    {
        $builds = $wago->latestBuilds();

        if ($this->option('build')) {
            $products = config('gear.ptr.products');
            $product = array_search($this->option('build'), array_intersect_key($builds, $products), true) ?: 'ptr';

            return new PtrBuild($product, $this->option('build'), $products[$product] ?? 'ptr');
        }

        $ptr = PtrBuild::latest($builds);

        if ($ptr === null) {
            $this->components->info("No PTR build is ahead of live {$builds['wow']}.");
        }

        return $ptr;
    }
}
