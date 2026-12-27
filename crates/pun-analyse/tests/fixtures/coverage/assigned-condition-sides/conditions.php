<?php

declare(strict_types=1);

namespace AssignedConditionSides;

use DateTime;

use function PHPStan\dumpType;

final class Box
{
    public float $width = 1.0;

    public bool $open = true;
}

// The formula of the assigned condition is too large to negate: where it is false, each side of its `||` is false.

function firstSide(?DateTime $date, Box $box, bool $a, bool $b): string
{
    $missing = $date === null || ($a || $b ? $box->width > 0 || $box->open : $box->width > 0);
    if ($missing) {
        dumpType($date);

        return '';
    }
    dumpType($date);

    return $date->format('c');
}

function lastSide(?DateTime $date, Box $box, bool $a, bool $b): bool
{
    $missing = ($a || $b ? $box->width > 0 || $box->open : $box->width > 0) || $date === null;
    if ($missing) {
        dumpType($date);
    } else {
        dumpType($date);
    }
    dumpType($date);

    return $missing;
}

function threeSides(?DateTime $date, mixed $value, Box $box, bool $a, bool $b): bool
{
    $missing = $date === null || ($a || $b ? $box->width > 0 || $box->open : $box->width > 0) || !is_string($value);
    if ($missing) {
        dumpType($date);
        dumpType($value);
    } else {
        dumpType($date);
        dumpType($value);
    }
    dumpType($date);
    dumpType($value);

    return $missing;
}

function conjunctionInSide(?DateTime $date, ?DateTime $other, Box $box, bool $a, bool $b): bool
{
    $missing = $other === null || ($date === null && ($a || $b ? $box->width > 0 || $box->open : $box->width > 0));
    if ($missing) {
        dumpType($date);
        dumpType($other);
    } else {
        dumpType($date);
        dumpType($other);
    }
    dumpType($date);
    dumpType($other);

    return $missing;
}

// Its negation has no formula at all: where it is false the condition is true, and the other way round.

function negatedConjunction(?DateTime $date, Box $box, bool $a, bool $b): bool
{
    $present = !($date === null && ($a || $b ? $box->width > 0 || $box->open : $box->width > 0));
    if ($present) {
        dumpType($date);
    } else {
        dumpType($date);
    }
    dumpType($date);

    return $present;
}

function negatedDisjunction(?DateTime $date, Box $box, bool $a, bool $b): bool
{
    $present = !($date === null || ($a || $b ? $box->width > 0 || $box->open : $box->width > 0));
    if ($present) {
        dumpType($date);
    } else {
        dumpType($date);
    }
    dumpType($date);

    return $present;
}

function negatedTwice(?DateTime $date, Box $box, bool $a, bool $b): bool
{
    $both = !!($date === null && ($a || $b ? $box->width > 0 || $box->open : $box->width > 0));
    if ($both) {
        dumpType($date);
    } else {
        dumpType($date);
    }
    dumpType($date);

    return $both;
}

// Nothing is known of a side: one of them may be true where a conjunction is false, and a variable may change.

function disjunctionInConjunction(?DateTime $date, ?DateTime $other, Box $box, bool $a, bool $b): bool
{
    $both = $other !== null && ($date === null || ($a || $b ? $box->width > 0 || $box->open : $box->width > 0));
    if ($both) {
        dumpType($date);
        dumpType($other);
    } else {
        dumpType($date);
        dumpType($other);
    }
    dumpType($date);
    dumpType($other);

    return $both;
}

function assignedAfter(?DateTime $date, Box $box, bool $a, bool $b): bool
{
    $missing = $date === null || ($a || $b ? $box->width > 0 || $box->open : $box->width > 0);
    $date = $a ? null : $date;
    if ($missing) {
        dumpType($date);
    } else {
        dumpType($date);
    }

    return $missing;
}

function assignedInSide(?DateTime $date, ?DateTime $next, Box $box, bool $a, bool $b): bool
{
    $missing = $date === null || ($a || $b ? $box->width > 0 || $box->open : $box->width > 0)
        || ($date = $next) === null;
    if ($missing) {
        dumpType($date);
    } else {
        dumpType($date);
    }
    dumpType($date);

    return $missing;
}
