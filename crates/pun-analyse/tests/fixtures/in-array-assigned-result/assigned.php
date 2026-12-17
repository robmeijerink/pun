<?php

declare(strict_types=1);

namespace InArrayAssignedResult;

final class Rows
{
    /** @param list<string|null> $mapping */
    public function __construct(private readonly array $mapping) {}

    public function parse(): int
    {
        $hasStock = in_array('qty', $this->mapping, true) || $this->locations() !== [];

        if (! in_array('title', $this->mapping, true)) {
            return 0;
        }

        if (! $hasStock) {
            return 1;
        }

        return 2;
    }

    /** @return list<int> */
    private function locations(): array
    {
        return [];
    }
}

/** @param list<string|null> $m */
function otherNeedle(array $m): bool
{
    $has = in_array('qty', $m, true);
    if (in_array('title', $m, true)) {
        \PHPStan\dumpType($has);
    } else {
        \PHPStan\dumpType($has);
    }
    \PHPStan\dumpType($has);

    return $has;
}

/** @param list<string|null> $m */
function negatedOtherNeedle(array $m): bool
{
    $has = in_array('qty', $m, true);
    if (! in_array('title', $m, true)) {
        \PHPStan\dumpType($has);
    }

    return $has;
}

/** @param list<string|null> $m */
function variableNeedle(array $m, string $x): bool
{
    $has = in_array($x, $m, true);
    if (in_array('title', $m, true)) {
        \PHPStan\dumpType($has);
    }

    return $has;
}

/** @param list<string|null> $m */
function assignedNarrowsHaystack(array $m): int
{
    $has = in_array('qty', $m, true);
    if ($has) {
        \PHPStan\dumpType($m);

        return 1;
    }
    \PHPStan\dumpType($m);

    return 0;
}

/** @param list<string|null> $m */
function truthyCallNarrowsHaystack(array $m): int
{
    if (! in_array('title', $m, true)) {
        \PHPStan\dumpType($m);

        return 0;
    }
    \PHPStan\dumpType($m);

    return 1;
}
