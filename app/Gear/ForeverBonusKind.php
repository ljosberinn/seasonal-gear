<?php

namespace App\Gear;

/**
 * What a conditional bonus such as "Deals 3 times as much damage to Undead" depends on.
 */
enum ForeverBonusKind: string
{
    case Target = 'target';
    case Area = 'area';
    case Situation = 'situation';

    public function label(): string
    {
        return match ($this) {
            self::Target => 'Against target',
            self::Area => 'In area',
            self::Situation => 'Situational',
        };
    }

    public function anyLabel(): string
    {
        return 'Any '.$this->value;
    }
}
