<?php

declare(strict_types=1);

namespace ChainedMatches;

final class Morph
{
    public function getMorphClass(): string
    {
        return static::class;
    }
}

final class MatchKind
{
    public static function label(string $type): string
    {
        $kind = match ($type) {
            (new Morph())->getMorphClass() => 'support',
            'span' => 'span',
            default => 'whole',
        };

        return match ($kind) {
            'support' => 'Support',
            'span' => 'Span',
            default => 'Whole',
        };
    }

    public static function narrowed(string $type): string
    {
        $kind = match ($type) {
            'x' => 'support',
            default => 'whole',
        };
        if ($kind === 'support') {
            return 'S';
        }

        return match ($kind) {
            'support' => 'Support',
            default => 'Whole',
        };
    }

    public static function impossible(string $type): string
    {
        $kind = match ($type) {
            'x' => 'support',
            default => 'whole',
        };

        return match ($kind) {
            'nope' => 'Nope',
            default => 'Whole',
        };
    }

    public static function nested(string $type): string
    {
        return match (match ($type) { 'x' => 'support', default => 'whole' }) {
            'support' => 'Support',
            default => 'Whole',
        };
    }


    /** @param list<string> $types */
    public static function mapped(array $types): string
    {
        $kind = match ($types[0]) {
            'a' => 'support',
            'b' => 'span',
            default => 'whole',
        };

        return implode('', array_map(fn (array $pair) => match ($pair[0]) {
            'support' => 'Support',
            'span' => 'Span',
            default => 'Whole',
        }, [[$kind, 'x']]));
    }

    /** @param list<string> $types */
    public static function filtered(array $types): int
    {
        $kind = match ($types[0]) {
            'a' => 'support',
            default => 'whole',
        };

        return count(array_filter([[$kind, 1]], static fn (array $pair): bool => match ($pair[0]) {
            'support' => true,
            default => false,
        }));
    }

    /**
     * @param list<string> $types
     * @return list<array{string, int}>
     */
    public static function sorted(array $types): array
    {
        $kind = match ($types[0]) {
            'a' => 'support',
            default => 'whole',
        };
        $pairs = [[$kind, 1], ['whole', 2]];
        usort($pairs, static function (array $a, array $b): int {
            return match ($a[0]) {
                'support' => -1,
                default => $a[1] <=> $b[1],
            };
        });

        return $pairs;
    }

    /** @param list<string> $types */
    public static function mappedImpossible(array $types): string
    {
        $kind = match ($types[0]) {
            'a' => 'support',
            default => 'whole',
        };

        return implode('', array_map(fn (array $pair) => match ($pair[0]) {
            'support' => 'Support',
            'nope' => 'Nope',
            default => 'Whole',
        }, [[$kind, 'x']]));
    }

    /** @param list<string> $types */
    public static function captured(array $types): string
    {
        $kind = match ($types[0]) {
            'a' => 'support',
            default => 'whole',
        };
        $label = function () use ($kind): string {
            return match ($kind) {
                'support' => 'S',
                'nope' => 'N',
                default => 'W',
            };
        };

        return $label();
    }
}
