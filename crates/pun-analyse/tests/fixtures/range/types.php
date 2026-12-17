<?php

namespace Range;

use function PHPStan\dumpType;

/**
 * @param 0|1 $zeroOrOne
 * @param int<0, 5> $low
 * @param int<3, 9> $high
 * @param numeric-string $numeric
 * @param non-empty-string $nonEmpty
 */
function types(int $a, int $b, float $f, string $s, $zeroOrOne, $low, $high, $numeric, $nonEmpty, int|string $either, mixed $any, bool $flag): void
{
    dumpType(range(0, 3));
    dumpType(range(3, 0));
    dumpType(range(0, 10, 3));
    dumpType(range(10, 1, -3));
    dumpType(range(0, 1, 0.25));
    dumpType(range(0, 1, 0.3));
    dumpType(range(1.5, 3));
    dumpType(range(0, 3, 1.0));
    dumpType(range(5, 5));
    dumpType(range('a', 'e'));
    dumpType(range('e', 'a', 2));
    dumpType(range('A', 'z', 10));
    dumpType(range('1', '3'));
    dumpType(range('10', '12'));
    dumpType(range('1.5', '3'));
    dumpType(range('a', 3));
    dumpType(range(0, 'c'));
    dumpType(range('a', 'c', 1.5));
    dumpType(range(0, 100));
    dumpType(range(0, 1000, 2));
    dumpType(range(0.0, 100.0, 0.5));
    dumpType(range('a', 'z'));
    dumpType(range(PHP_INT_MAX - 2, PHP_INT_MAX));
    dumpType(range(PHP_INT_MIN, PHP_INT_MAX));
    dumpType(range(0, 10, 0));
    dumpType(range(1, 10, 20));
    dumpType(range(1, 10, -1));
    dumpType(range($zeroOrOne, 3));
    dumpType(range(start: 0, end: 2));
    dumpType(range($a, $b));
    dumpType(range(0, $a - 1));
    dumpType(range($low, $high));
    dumpType(range($a, $b, 2));
    dumpType(range($a, $b, 0.5));
    dumpType(range($f, $f));
    dumpType(range($a, $f));
    dumpType(range($numeric, $numeric));
    dumpType(range($s, $s));
    dumpType(range($nonEmpty, 'z'));
    dumpType(range($either, $either));
    dumpType(range($any, $any));
    dumpType(range($flag, 3));
}

function lowest(int $n): int
{
    return min(range(0, $n - 1));
}

function highest(int $a, int $b): int
{
    return max(range($a, $b));
}

function last(int $n): int
{
    foreach (range(1, $n) as $i) {
        $last = $i;
    }

    return $last;
}

function none(int $a, int $b): bool
{
    return range($a, $b) === [];
}

function counted(int $a, int $b): bool
{
    return count(range($a, $b)) > 0;
}
