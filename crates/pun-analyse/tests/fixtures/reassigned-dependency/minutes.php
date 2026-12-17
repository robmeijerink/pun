<?php

declare(strict_types=1);

namespace ReassignedDependency;

function minutes(?int $stored, bool $isFallbackAllowed, float $hours): int
{
    $isFallback = $isFallbackAllowed && $stored === null;
    if ($isFallback) {
        $stored = (int) round($hours * 60);
    }
    if ($stored === null) {
        \PHPStan\dumpType($isFallback);

        return 0;
    }
    \PHPStan\dumpType($isFallback);
    if (! $isFallback) {
        return $stored;
    }

    return -$stored;
}

function otherwise(?int $stored, bool $isFallbackAllowed, bool $useDefault): int
{
    $isFallback = $isFallbackAllowed && $stored === null;
    if ($useDefault) {
        $count = 1;
    } else {
        $stored = 60;
        $count = 2;
    }
    if ($stored === null) {
        return $count;
    }
    \PHPStan\dumpType($isFallback);

    return $stored;
}

function untouched(?int $stored, bool $isFallbackAllowed, bool $useDefault): int
{
    $isFallback = $isFallbackAllowed && $stored === null;
    if ($useDefault) {
        $count = 1;
    } else {
        $count = 2;
    }
    if ($isFallback) {
        \PHPStan\dumpType($stored);

        return $count;
    }

    return $stored ?? 0;
}
