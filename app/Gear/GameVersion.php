<?php

namespace App\Gear;

/**
 * Game versions served from a season gear dataset. WoW Forever has its own catalog and isn't one.
 */
enum GameVersion: string
{
    case Retail = 'retail';
    case Ptr = 'ptr';

    public function label(): string
    {
        return match ($this) {
            self::Retail => 'Retail',
            self::Ptr => 'PTR',
        };
    }

    public function icon(): string
    {
        return 'retail.webp';
    }

    public function dataPath(): string
    {
        return (string) config(match ($this) {
            self::Retail => 'gear.data_path',
            self::Ptr => 'gear.ptr.data_path',
        });
    }

    /**
     * @return array<string, mixed>
     */
    public function season(): array
    {
        return $this->withOverrides('season');
    }

    /**
     * @return array<string, mixed>
     */
    public function expansion(): array
    {
        return $this->withOverrides('expansion');
    }

    /**
     * @return array<string, mixed>
     */
    private function withOverrides(string $section): array
    {
        $retail = config("gear.{$section}");

        return $this === self::Retail ? $retail : array_replace($retail, config("gear.ptr.{$section}"));
    }
}
