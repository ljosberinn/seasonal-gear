@php
    use App\Gear\GearCatalog;
    use App\Gear\GearStatistics;
    use App\Gear\Slot;
    use App\Gear\Stat;

    $profile = $overall['profile'];
    // a share this many points off the overall one gets the full diverging color
    $fullDeviation = 0.2;
    // every spec gets a full tier set, so a tier column would just repeat the same count
    $specSourceTypes = array_values(array_diff(array_keys($overall['bySource']), ['tier']));
    $maxItems = max(array_map(fn (array $spec): int => $spec['profile']['items'], $specs));
    $slots = array_values(array_filter(Slot::cases(), fn (Slot $slot): bool => collect($specs)->contains(fn (array $spec): bool => $spec['coverage'][$slot->value] !== null)));
    $slotMax = collect($slots)->mapWithKeys(fn (Slot $slot): array => [$slot->value => max(1, ...array_map(fn (array $spec): int => $spec['coverage'][$slot->value] ?? 0, $specs))]);
    $shareCell = fn (array $rowProfile, string $stat): array => [
        'value' => round(GearStatistics::share($rowProfile, $stat) * 100).'%',
        'intensity' => (GearStatistics::share($rowProfile, $stat) - GearStatistics::share($profile, $stat)) / $fullDeviation,
        'title' => GearStatistics::STAT_NAMES[$stat].': '.$rowProfile['presence'][$stat].' of '.$rowProfile['rated'].' items, '.round(GearStatistics::share($profile, $stat) * 100).'% overall',
    ];
@endphp

<x-layout title="Statistics" :build="$meta['build']" :preview="$preview">
    <div class="mx-auto max-w-7xl px-4 py-8 sm:px-6">
        <h1 class="text-2xl font-semibold">Statistics</h1>
        <p class="mt-2 max-w-3xl text-gray-600 dark:text-gray-400">
            How {{ $meta['season']['name'] }} raid, tier set and dungeon loot is spread across specs, slots and secondary stats.
            Other sources are left out, since their gear either can't reach the highest upgrade track or lets you pick the stats.
        </p>

        @if ($highlights !== [])
            <ul class="mt-6 max-w-3xl list-disc space-y-2 pl-5 text-sm">
                @isset($highlights['items'])
                    <li>
                        <x-stats.spec-chip :spec="$highlights['items']['fewest']" /> has the fewest items ({{ $highlights['items']['fewest']['profile']['items'] }}),
                        <x-stats.spec-chip :spec="$highlights['items']['most']" /> the most ({{ $highlights['items']['most']['profile']['items'] }}).
                    </li>
                @endisset
                @isset($highlights['stats'])
                    <li>
                        <x-stats.stat-label long :stat="$highlights['stats']['rarest']" class="align-middle font-medium" /> is the rarest secondary at {{ round($highlights['stats']['rarestShare'] * 100) }}% of items,
                        <x-stats.stat-label long :stat="$highlights['stats']['commonest']" class="align-middle font-medium" /> the most common at {{ round($highlights['stats']['commonestShare'] * 100) }}%.
                    </li>
                @endisset
                @isset($highlights['gaps'])
                    <li>
                        {{ $highlights['gaps']['specs'] }} of {{ Str::plural('spec', $highlights['gaps']['of'], prependCount: true) }} can't fill every slot from season content.
                        The most common gap is <span class="inline-flex items-center gap-1.5 align-middle font-medium"><x-stats.slot-icon :for="Slot::from($highlights['gaps']['slot'])" />{{ Slot::from($highlights['gaps']['slot'])->label() }}</span> ({{ Str::plural('spec', $highlights['gaps']['slotSpecs'], prependCount: true) }}).
                    </li>
                @endisset
                @isset($highlights['lean'])
                    <li>
                        <x-stats.instance-chip :instance="$highlights['lean']['instance']" /> leans furthest {{ $highlights['lean']['share'] > $highlights['lean']['overall'] ? 'toward' : 'away from' }}
                        <x-stats.stat-label long :stat="$highlights['lean']['stat']" class="align-middle font-medium" /> with {{ round($highlights['lean']['share'] * 100) }}% of its items vs. {{ round($highlights['lean']['overall'] * 100) }}% overall.
                    </li>
                @endisset
            </ul>
        @endif

        <div class="grid gap-x-12 lg:grid-cols-2">
            <x-stats.section title="Secondary Stats">
                <x-slot:description>Share of items with fixed secondaries that carry each stat. Items have two secondaries, so an even pool puts every stat at 50%.</x-slot:description>
                <x-stats.bars reference-label="Even split" :rows="array_map(fn (string $stat): array => ['stat' => $stat, 'count' => $profile['presence'][$stat], 'share' => GearStatistics::share($profile, $stat), 'reference' => 0.5], Stat::SECONDARY_KEYS)" />
            </x-stats.section>

            <x-stats.section title="Stat Pairs">
                <x-slot:description>Which two secondaries appear together. There are six pairs, so an even pool gives each about 17%.</x-slot:description>
                <x-stats.bars reference-label="Even split" :rows="array_map(fn (string $pair): array => ['stat' => $pair, 'count' => $profile['pairs'][$pair], 'share' => GearStatistics::share($profile, $pair), 'reference' => 1 / 6], GearStatistics::pairKeys())" />
            </x-stats.section>
        </div>

        <x-stats.section title="Specs">
            <x-slot:description>Items each spec can use, and how often each secondary shows up for it compared to all season items. Armor type, primary stat and weapon restrictions drive the differences. Pick a spec for its slot-by-slot breakdown.</x-slot:description>
            <div class="overflow-x-auto rounded-md border border-gray-200 dark:border-gray-800">
                <table data-sticky-labels class="min-w-full text-sm">
                    <thead class="bg-gray-50 text-xs tracking-wide text-gray-500 uppercase dark:bg-gray-900/40 dark:text-gray-400">
                        <tr>
                            <th class="px-3 py-2 text-left">Spec</th>
                            <th class="px-3 py-2 text-left">Items</th>
                            @foreach ($specSourceTypes as $type)
                                <th class="px-2 py-2">{{ GearCatalog::SOURCE_TYPES[$type] }}</th>
                            @endforeach
                            @foreach (Stat::SECONDARY_KEYS as $stat)
                                <th class="px-2 py-2"><x-stats.stat-label :stat="$stat" class="normal-case" /></th>
                            @endforeach
                        </tr>
                    </thead>
                    <tbody class="divide-y divide-gray-100 dark:divide-gray-800 *:even:bg-gray-50 dark:*:even:bg-gray-900/40">
                        @foreach ($specs as $spec)
                            <tr>
                                <td class="px-3 py-1.5 whitespace-nowrap">
                                    <a href="{{ route('statistics.spec', ['class' => $spec['classKey'], 'spec' => $spec['specKey']]) }}" class="inline-flex items-center gap-2 hover:underline">
                                        <img src="https://wow.zamimg.com/images/wow/icons/medium/{{ $spec['icon'] }}.jpg" alt="" width="20" height="20" class="size-5 shrink-0 rounded-sm">
                                        <span class="max-sm:flex max-sm:flex-col">{{ $spec['specName'] }} <span class="text-gray-500 max-sm:text-xs dark:text-gray-400">{{ $spec['className'] }}</span></span>
                                    </a>
                                </td>
                                <td class="px-3 py-1.5" title="{{ $spec['profile']['items'] }} items">
                                    <div class="flex items-center gap-2">
                                        <div class="h-2.5 w-24 shrink-0 max-sm:hidden"><div class="h-full rounded-r bg-(--viz-series)" style="width: {{ $spec['profile']['items'] / $maxItems * 100 }}%"></div></div>
                                        <span class="tabular-nums">{{ $spec['profile']['items'] }}</span>
                                    </div>
                                </td>
                                @foreach ($specSourceTypes as $type)
                                    <td class="px-2 py-1.5 text-center text-gray-600 tabular-nums dark:text-gray-400">{{ $spec['bySource'][$type] }}</td>
                                @endforeach
                                @foreach (Stat::SECONDARY_KEYS as $stat)
                                    @php($cell = $shareCell($spec['profile'], $stat))
                                    <x-stats.heat-cell tone="diverging" :value="$cell['value']" :intensity="$cell['intensity']" :title="$cell['title']" />
                                @endforeach
                            </tr>
                        @endforeach
                    </tbody>
                </table>
            </div>
            <x-stats.diverging-legend />
        </x-stats.section>

        <x-stats.section title="Slot Coverage">
            <x-slot:description>Season items per slot for each spec. Darker cells have more options than other specs get for that slot. A highlighted 0 is a slot season content leaves empty while other sources do cover it; a dash is a slot the spec can't use. Counts link to the matching gear.</x-slot:description>
            <div class="overflow-x-auto rounded-md border border-gray-200 dark:border-gray-800">
                <table data-sticky-labels class="min-w-full text-sm">
                    <thead class="bg-gray-50 text-xs text-gray-500 dark:bg-gray-900/40 dark:text-gray-400">
                        <tr>
                            <th class="px-3 py-2 text-left tracking-wide uppercase">Spec</th>
                            @foreach ($slots as $slot)
                                <th class="px-2 py-2 font-medium whitespace-nowrap">
                                    <span class="flex flex-col items-center gap-1"><x-stats.slot-icon :for="$slot" />{{ $slot->label() }}</span>
                                </th>
                            @endforeach
                        </tr>
                    </thead>
                    <tbody class="divide-y divide-gray-100 dark:divide-gray-800 *:even:bg-gray-50 dark:*:even:bg-gray-900/40">
                        @foreach ($specs as $spec)
                            <tr>
                                <td class="px-3 py-1 whitespace-nowrap">
                                    <a href="{{ route('statistics.spec', ['class' => $spec['classKey'], 'spec' => $spec['specKey']]) }}" class="inline-flex items-center gap-2 hover:underline">
                                        <img src="https://wow.zamimg.com/images/wow/icons/medium/{{ $spec['icon'] }}.jpg" alt="" width="20" height="20" class="size-5 shrink-0 rounded-sm">
                                        <span class="max-sm:flex max-sm:flex-col">{{ $spec['specName'] }} <span class="text-gray-500 max-sm:text-xs dark:text-gray-400">{{ $spec['className'] }}</span></span>
                                    </a>
                                </td>
                                @foreach ($slots as $slot)
                                    @php($count = $spec['coverage'][$slot->value])
                                    @if ($count === null)
                                        <x-stats.heat-cell tone="none" value="–" class="text-gray-500 dark:text-gray-400" :title="$spec['specName'].' can\'t use '.$slot->label()" />
                                    @elseif ($count === 0)
                                        <x-stats.heat-cell tone="gap" :value="0" :href="route('gear.class', ['class' => $spec['classKey'], 'spec' => $spec['specKey'], 'slot' => $slot->value, 'sources' => array_keys(GearCatalog::SOURCE_TYPES)])" :title="'No season '.$slot->label().' for '.$spec['specName'].' '.$spec['className']" />
                                    @else
                                        <x-stats.heat-cell :value="$count" :intensity="$count / $slotMax[$slot->value]" :href="route('gear.class', ['class' => $spec['classKey'], 'spec' => $spec['specKey'], 'slot' => $slot->value])" :title="$count.' '.$slot->label().' options'" />
                                    @endif
                                @endforeach
                            </tr>
                        @endforeach
                    </tbody>
                </table>
            </div>
        </x-stats.section>

        <x-stats.section title="Instances">
            <x-slot:description>How each instance's loot compares to all season items, colored like the spec table. Tier pieces count toward the raid. Small instances swing on a single item, so read their colors loosely.</x-slot:description>
            <div class="overflow-x-auto rounded-md border border-gray-200 dark:border-gray-800">
                <table data-sticky-labels class="min-w-full text-sm">
                    <thead class="bg-gray-50 text-xs tracking-wide text-gray-500 uppercase dark:bg-gray-900/40 dark:text-gray-400">
                        <tr>
                            <th class="px-3 py-2 text-left">Instance</th>
                            <th class="px-3 py-2 text-left">Type</th>
                            <th class="px-2 py-2">Items</th>
                            @foreach (Stat::SECONDARY_KEYS as $stat)
                                <th class="px-2 py-2"><x-stats.stat-label :stat="$stat" class="normal-case" /></th>
                            @endforeach
                        </tr>
                    </thead>
                    <tbody class="divide-y divide-gray-100 dark:divide-gray-800 *:even:bg-gray-50 dark:*:even:bg-gray-900/40">
                        @foreach ($instances as $instance)
                            <tr>
                                <td class="px-3 py-1.5 whitespace-nowrap">
                                    <a href="{{ route('statistics.instance', $instance['id']) }}" class="inline-flex items-center gap-2 hover:underline">
                                        <x-stats.instance-icon :icon="$instance['icon']" />
                                        {{ $instance['name'] }}
                                    </a>
                                </td>
                                <td class="px-3 py-1.5 text-gray-600 dark:text-gray-400">{{ GearCatalog::SOURCE_TYPES[$instance['type']] }}</td>
                                <td class="px-2 py-1.5 text-center tabular-nums">{{ $instance['profile']['items'] }}</td>
                                @foreach (Stat::SECONDARY_KEYS as $stat)
                                    @php($cell = $shareCell($instance['profile'], $stat))
                                    <x-stats.heat-cell tone="diverging" :value="$cell['value']" :intensity="$cell['intensity']" :title="$cell['title']" />
                                @endforeach
                            </tr>
                        @endforeach
                    </tbody>
                </table>
            </div>
            <x-stats.diverging-legend />
        </x-stats.section>
    </div>
</x-layout>
