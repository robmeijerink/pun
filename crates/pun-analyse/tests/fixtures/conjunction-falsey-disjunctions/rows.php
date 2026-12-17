<?php

declare(strict_types=1);

namespace App;

// #202: after `(A || B) && (C || D)` is false, only one of the two groups is known false.
function parseRow(mixed $count, mixed $weight): string
{
    if ((!is_numeric($count) || (float) $count === 0.0) && (!is_numeric($weight) || (float) $weight === 0.0)) {
        return 'empty';
    }

    if (!is_numeric($weight)) {
        \PHPStan\dumpType($count);
        \PHPStan\dumpType($weight);

        return 'invalid weight: ' . ($weight ?? 'none');
    }

    return 'ok';
}

function oneDisjunction(mixed $count, mixed $weight): void
{
    if ((!is_numeric($count) || (float) $count === 0.0) && !is_numeric($weight)) {
        return;
    }
    if (!is_numeric($weight)) {
        \PHPStan\dumpType($count);
        \PHPStan\dumpType($weight);
    }
    if (!is_numeric($count)) {
        \PHPStan\dumpType($weight);
    }
}

// The true branch narrows both groups.
function truthy(int|string $c, int|string $d): void
{
    if ((is_int($c) || is_int($c)) && (is_int($d) || is_int($d))) {
        \PHPStan\dumpType($c);
        \PHPStan\dumpType($d);
    }
}

// A plain `A && B`: true narrows both, false narrows neither, and the holders still tie one side to the other.
function plain(int|string $c, int|string $d): void
{
    if (is_int($c) && is_int($d)) {
        \PHPStan\dumpType($c);
        \PHPStan\dumpType($d);

        return;
    }
    \PHPStan\dumpType($c);
    if (is_int($c)) {
        \PHPStan\dumpType($d);
    }
}
