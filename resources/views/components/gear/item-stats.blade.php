@props([
    'item',
    // secondary stat keys to emphasize, e.g. the ones filtered by
    'highlighted' => [],
])

@php
    // same identity colors as the stat filter chips on the gear page
    $stats = [
        'crit' => ['label' => 'Crit', 'text' => 'text-red-600 dark:text-red-400'],
        'haste' => ['label' => 'Haste', 'text' => 'text-amber-700 dark:text-amber-400'],
        'mastery' => ['label' => 'Mastery', 'text' => 'text-purple-600 dark:text-purple-400'],
        'vers' => ['label' => 'Vers', 'text' => 'text-green-700 dark:text-green-400'],
    ];
@endphp

<div class="flex flex-wrap gap-x-3">
    @if ($item['choiceStats'])
        {{-- crafters pick these secondaries through reagents, while drops roll them --}}
        <span class="text-gray-500 dark:text-gray-400">{{ in_array('crafted', array_column($item['sources'], 'type'), true) ? 'Your Choice' : 'Random' }}</span>
    @elseif ($item['secondaries'] !== [])
        <span class="whitespace-nowrap">
            @foreach (App\Gear\GearCatalog::rankSecondaries($item['secondaries']) as $ranked)
                @if ($ranked['relation'])
                    <span class="text-gray-500 dark:text-gray-400">{{ $ranked['relation'] }}</span>
                @endif
                <span @class([$stats[$ranked['stat']]['text'], 'font-semibold' => in_array($ranked['stat'], $highlighted, true)])>{{ $stats[$ranked['stat']]['label'] }}</span>
            @endforeach
        </span>
    @endif
</div>
@if ($item['sockets'] || $item['onUse'] || $item['onEquip'])
    <div class="text-xs text-gray-500 dark:text-gray-400">
        {{ collect([
            $item['sockets'] ? Str::plural('Socket', $item['sockets'], prependCount: true) : null,
            $item['onUse'] ? 'On Use' : null,
            $item['onEquip'] ? 'On Equip' : null,
        ])->filter()->implode(' | ') }}
    </div>
@endif
