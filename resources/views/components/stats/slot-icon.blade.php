@props(['for'])

@php
    use App\Gear\Slot;

    // generic item art per slot; chest reuses the site logo, which is itself a chest piece
    $icon = match ($for) {
        Slot::Head => 'inv_helmet_03',
        Slot::Neck => 'inv_jewelry_amulet_03',
        Slot::Shoulder => 'inv_shoulder_02',
        Slot::Back => 'inv_misc_cape_18',
        Slot::Chest => null,
        Slot::Wrist => 'inv_bracer_07',
        Slot::Hands => 'inv_gauntlets_04',
        Slot::Waist => 'inv_belt_03',
        Slot::Legs => 'inv_pants_02',
        Slot::Feet => 'inv_boots_05',
        Slot::Finger => 'inv_jewelry_ring_03',
        Slot::Trinket => 'inv_jewelry_talisman_07',
        Slot::OneHand => 'inv_sword_04',
        Slot::TwoHand => 'inv_axe_09',
        Slot::MainHand => 'inv_mace_01',
        Slot::OffHand => 'inv_shield_06',
        Slot::Ranged => 'inv_weapon_bow_07',
    };
@endphp

<img src="{{ $icon === null ? asset('logo.jpg') : 'https://wow.zamimg.com/images/wow/icons/medium/'.$icon.'.jpg' }}" alt="" width="20" height="20" {{ $attributes->class('size-5 shrink-0 rounded-sm') }}>
