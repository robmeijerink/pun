<?php

declare(strict_types=1);

namespace BenevolentMixedBuiltins;

use function PHPStan\dumpType;

function takesInt(int $value): void
{
}

/**
 * @param array<string, mixed> $entry
 * @param list<array<string, mixed>> $rows
 */
function schedule(array $entry, array $rows): string
{
    takesInt(strtotime($entry['start']));
    takesInt(array_sum(array_column($rows, 'minutes')));

    return date('Y-m-d', strtotime($entry['start']) + ($entry['days'] * 86400));
}

/**
 * @param array<string, mixed> $entry
 * @param list<mixed> $values
 * @param non-empty-list<mixed> $nonEmpty
 * @param list<int> $ints
 * @param list<float> $floats
 */
function types(array $entry, array $values, array $nonEmpty, array $ints, array $floats, string $time): void
{
    dumpType(strtotime($entry['start']));
    dumpType(array_sum($values));
    dumpType(array_sum($nonEmpty));
    dumpType(array_sum([$entry['a'], $entry['b']]));
    // beside a float, a mixed value sums to a float
    dumpType(array_sum([$entry['a'], 1.5]));
    // without mixed, the unions stay strict
    dumpType(strtotime($time));
    dumpType(array_sum($ints));
    dumpType(array_sum($floats));
    takesInt(strtotime($time));
}
