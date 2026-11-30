@props([
    'icon' => null,
    // keeps the space of a missing icon, so names in a column line up
    'placeholder' => false,
])

@if ($icon !== null)
    <img src="https://wow.zamimg.com/images/wow/icons/medium/{{ $icon }}.jpg" alt="" width="20" height="20" {{ $attributes->class('size-5 shrink-0 rounded-sm') }}>
@elseif ($placeholder)
    <span {{ $attributes->class('size-5 shrink-0') }}></span>
@endif
