<?php

declare(strict_types=1);

namespace SpaceshipTypes;

use function PHPStan\dumpType;

/**
 * @param 1|2 $oneOrTwo
 * @param 2|3 $twoOrThree
 * @param int<5, 10> $high
 * @param int<0, 3> $low
 */
function check(int $a, int $b, string $s, string $t, float $f, int $oneOrTwo, int $twoOrThree, int $high, int $low): void
{
    dumpType($a <=> $b);
    dumpType($s <=> $t);
    dumpType($f <=> $a);
    dumpType(1 <=> 2);
    dumpType(2 <=> 2);
    dumpType(1.5 <=> 1);
    dumpType($oneOrTwo <=> 2);
    dumpType($oneOrTwo <=> $twoOrThree);
    dumpType($high <=> $low);
    dumpType($a <=> 0);
    dumpType('a' <=> 'b');
    dumpType(fn (int $x, int $y): int => $x <=> $y);
}
