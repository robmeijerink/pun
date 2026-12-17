<?php

declare(strict_types=1);

namespace IssetUnionOffsetLoop;

/**
 * @param list<'home'|'locker'> $kinds
 * @return array<string, int>
 */
function cheapest(array $kinds, int $price): array
{
    $best = [];

    foreach ($kinds as $kind) {
        if (! isset($best[$kind]) || $price < $best[$kind]['cents']) {
            $best[$kind] = ['cents' => $price];
        }
    }

    return array_map(fn (array $b): int => $b['cents'], $best);
}

/** @param list<'home'|'locker'> $kinds */
function writtenAfter(array $kinds, int $price): int
{
    $best = [];
    foreach ($kinds as $kind) {
        if (! isset($best[$kind]) || $price < $best[$kind]['cents']) {
            $price--;
        }
        $best[$kind] = ['cents' => $price];
    }

    return count($best);
}

/**
 * @param list<'home'|'locker'> $kinds
 * @param array{home?: array{cents: int}, locker?: array{cents: int}} $best
 */
function shapeParameter(array $kinds, array $best, int $price): int
{
    foreach ($kinds as $kind) {
        if (! isset($best[$kind]) || $price < $best[$kind]['cents']) {
            $best[$kind] = ['cents' => $price];
        }
    }

    return count($best);
}

/** @param list<'home'|'locker'> $kinds */
function separateIsset(array $kinds, int $price): int
{
    $best = [];
    foreach ($kinds as $kind) {
        if (isset($best[$kind])) {
            \PHPStan\dumpType($best[$kind]);
        }
        $best[$kind] = ['cents' => $price];
    }

    return count($best);
}

/**
 * @param array{}|array{home?: array{cents: int}, locker?: array{cents: int}} $union
 * @param array{home?: array{cents: int}, locker?: array{cents: int}} $shape
 * @param list<int> $list
 */
function mapped(array $union, array $shape, array $list): int
{
    \PHPStan\dumpType(array_map(fn (array $b): int => $b['cents'], $union));
    \PHPStan\dumpType(array_map(fn (array $b): int => $b['cents'], $shape));
    \PHPStan\dumpType(array_map(fn (int $i): string => (string) $i, $list));

    return count($union);
}
