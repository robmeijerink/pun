<?php

declare(strict_types=1);

namespace PowReturns;

function backoffMinutes(int $attempts): int
{
    return max(1, (int) pow(2, $attempts - 1));
}

function types(int $int, float $float, int|float $number): void
{
    \PHPStan\dumpType(pow(2, $int));
    \PHPStan\dumpType(pow($int, 2));
    \PHPStan\dumpType(pow(2.0, $int));
    \PHPStan\dumpType(pow($float, $float));
    \PHPStan\dumpType(pow($number, 2));
    \PHPStan\dumpType(pow(2, 3));
    \PHPStan\dumpType(pow(2, -1));
    \PHPStan\dumpType(pow(2.0, 0.5));
}
