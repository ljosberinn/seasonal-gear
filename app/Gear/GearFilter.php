<?php

namespace App\Gear;

readonly class GearFilter
{
    /**
     * @param  list<string>  $stats  secondary stat keys the item must all have
     * @param  list<string>  $sources  source types to include; empty means all
     * @param  array{id: int, armor: int, specs: array<string, array{id: int, primary: string, weapons: list<int>, shield?: bool, off_hand?: bool}>}|null  $class
     * @param  list<string>  $specs  spec keys of `$class` to match; empty means any
     * @param  string|null  $track  upgrade track key whose ranks the item links show; null means each item's best
     * @param  int|true|null  $itemSet  item set ID the item must belong to; true means any set, null means sets don't matter
     * @param  int|null  $encounter  journal encounter ID, or the lieutenants' pseudo-encounter, that raid loot and tier pieces must drop from; null means any boss. Other source types are unaffected.
     */
    public function __construct(
        public ?Slot $slot = null,
        public array $stats = [],
        public array $sources = [],
        public ?array $class = null,
        public array $specs = [],
        public ?string $track = null,
        public int|true|null $itemSet = null,
        public ?int $encounter = null,
    ) {}
}
