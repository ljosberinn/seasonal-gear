@props(['instance'])

<a href="{{ route('statistics.instance', $instance['id']) }}" {{ $attributes->class('inline-flex items-center gap-1.5 align-middle font-medium hover:underline') }}>
    <x-gear.achievement-icon :icon="$instance['icon']" />
    {{ $instance['name'] }}
</a>
