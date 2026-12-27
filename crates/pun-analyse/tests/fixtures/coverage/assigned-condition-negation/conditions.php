<?php

declare(strict_types=1);

namespace AssignedConditionNegation;

use DateTime;

use function PHPStan\dumpType;

final class Box
{
    public float $width = 1.0;

    public bool $open = true;
}

// The formula of the assigned condition is too large to negate: where the variable is false, nothing is known.

function ternary(?DateTime $date, Box $box, bool $a, bool $b): string
{
    $both = $date === null && ($a || $b ? $box->width > 0 || $box->open : $box->width > 0);
    dumpType($date);
    $text = $both ? 'yes' : 'no';
    dumpType($date);

    return $text;
}

function ifWithoutElse(?DateTime $date, Box $box, bool $a, bool $b): void
{
    $both = $date === null && ($a || $b ? $box->width > 0 || $box->open : $box->width > 0);
    if ($both) {
        echo 1;
    }
    dumpType($date);
}

function branches(?DateTime $date, Box $box, bool $a, bool $b): bool
{
    $both = $date === null && ($a || $b ? $box->width > 0 || $box->open : $box->width > 0);
    if ($both) {
        dumpType($date);
    } else {
        dumpType($date);
    }
    dumpType($date);

    return $both;
}

function comparedAfter(?DateTime $date, Box $box, bool $a, bool $b): string
{
    $both = $date === null && ($a || $b ? $box->width > 0 || $box->open : $box->width > 0);
    $text = $both ? 'yes' : 'no';
    if ($date !== null) {
        return $text . $date->format('c');
    }

    return $text;
}

function conjunctionInCondition(?DateTime $date, Box $box, bool $a, bool $b): void
{
    $both = $date === null && ($a && $b ? $box->width > 0 || $box->open : $box->width > 0);
    echo $both ? 'yes' : 'no';
    dumpType($date);
}

function disjunctionInElse(?DateTime $date, Box $box, bool $a, bool $b): void
{
    $both = $date === null && ($a || $b ? $box->width > 0 : $box->width > 0 || $box->open);
    echo $both ? 'yes' : 'no';
    dumpType($date);
}

function disjunctions(?DateTime $date, bool $a, bool $b, bool $c, bool $d, bool $e, bool $f): bool
{
    $all = $date === null
        && ($a || $b || $c) && ($a || $d || $e) && ($b || $d || $f) && ($c || $e || $f)
        && ($a || $b || $d) && ($a || $c || $f) && ($b || $c || $e) && ($d || $e || $f);
    if ($all) {
        dumpType($date);
    } else {
        dumpType($date);
    }
    dumpType($date);

    return $all;
}

// The formula is small enough to negate.

function singleCondition(?DateTime $date, Box $box, bool $a): bool
{
    $both = $date === null && ($a ? $box->width > 0 || $box->open : $box->width > 0);
    if ($both) {
        dumpType($date);
    } else {
        dumpType($date);
    }
    dumpType($date);

    return $both;
}

function noDisjunctionInArms(?DateTime $date, Box $box, bool $a, bool $b): void
{
    $both = $date === null && ($a || $b ? $box->width > 0 : $box->open);
    echo $both ? 'yes' : 'no';
    dumpType($date);
}

function propertyInElse(?DateTime $date, Box $box, bool $a, bool $b): void
{
    $both = $date === null && ($a || $b ? $box->width > 0 || $box->open : $box->open);
    echo $both ? 'yes' : 'no';
    dumpType($date);
}

function withoutTernary(?DateTime $date, Box $box, bool $a, bool $b): bool
{
    $both = $date === null && ($a || $b) && ($box->width > 0 || $box->open);
    if ($both) {
        dumpType($date);
    } else {
        dumpType($date);
    }
    dumpType($date);

    return $both;
}

// The condition too large to negate again, with other checks, and assigned and read in other ways.

function otherChecks(?DateTime $date, DateTime|Box $thing, mixed $value, Box $box, bool $a, bool $b): bool
{
    $all = $date === null && $thing instanceof DateTime && is_string($value)
        && ($a || $b ? $box->width > 0 || $box->open : $box->width > 0);
    if ($all) {
        dumpType($date);
        dumpType($thing);
        dumpType($value);
    } else {
        dumpType($date);
        dumpType($thing);
        dumpType($value);
    }
    dumpType($date);
    dumpType($thing);
    dumpType($value);

    return $all;
}

function negated(?DateTime $date, Box $box, bool $a, bool $b): bool
{
    $both = $date === null && ($a || $b ? $box->width > 0 || $box->open : $box->width > 0);
    if (!$both) {
        dumpType($date);
    } else {
        dumpType($date);
    }
    dumpType($date);

    return $both;
}

function earlyReturn(?DateTime $date, Box $box, bool $a, bool $b): string
{
    $both = $date === null && ($a || $b ? $box->width > 0 || $box->open : $box->width > 0);
    if ($both) {
        return 'none';
    }
    dumpType($date);

    return $date?->format('c') ?? 'narrow';
}

function assignedInCondition(?DateTime $date, Box $box, bool $a, bool $b): bool
{
    if ($both = $date === null && ($a || $b ? $box->width > 0 || $box->open : $box->width > 0)) {
        dumpType($date);
    } else {
        dumpType($date);
    }
    dumpType($date);

    return $both;
}

function chained(?DateTime $date, Box $box, bool $a, bool $b): bool
{
    $copy = $both = $date === null && ($a || $b ? $box->width > 0 || $box->open : $box->width > 0);
    if ($copy) {
        dumpType($date);
    } else {
        dumpType($date);
    }
    dumpType($date);

    return $both;
}
