<?php

declare(strict_types=1);

namespace VariadicAssertions;

use function PHPStan\dumpType;

/** @phpstan-assert-if-true string $values */
function allStrings(mixed ...$values): bool
{
    return $values !== [];
}

/** @phpstan-assert-if-true string|int $values */
function allKeys(mixed ...$values): bool
{
    return $values !== [];
}

/** @phpstan-assert-if-true string|int $value */
function isKey(mixed $value): bool
{
    return $value !== null;
}

/** @phpstan-assert-if-true !null $values */
function noNull(string $label, mixed ...$values): bool
{
    return $label !== '' && $values !== [];
}

/** @phpstan-assert int $values */
function ints(mixed ...$values): void
{
    if ($values === []) {
        throw new \LogicException();
    }
}

function narrows(?string $a, ?string $b, int|string $c, mixed $m): void
{
    if (allStrings($a, $c, $m)) {
        dumpType([$a, $c, $m]);
    } else {
        dumpType([$a, $c, $m]);
    }
}

function always(int|string $c, mixed $m): void
{
    ints($c, $m);
    dumpType([$c, $m]);
}

function excluded(?string $a, ?string $b): void
{
    if (noNull('x', $a, $b)) {
        dumpType([$a, $b]);
    } else {
        dumpType([$a, $b]);
    }
}

function secondArgumentIsUnsure(string $s, ?string $n, mixed $m, int $i): void
{
    if (allStrings($s, $n)) {
        dumpType($n);
    }
    if (allStrings('x', $m)) {
        dumpType($m);
    }
    ints($i, $m);
}

function secondArgumentNeverIs(string $s, int $i): void
{
    if (allStrings($s, $i)) {
        dumpType($s);
    }
}

function everyArgumentIs(string $s, string $t, int $i): void
{
    if (allStrings($s, $t)) {
        dumpType($s);
    }
    if (allStrings($i, $i)) {
        dumpType($i);
    }
    ints($i, $i);
}

function assertedUnion(?string $a, mixed $m, float $f, int|string $k): void
{
    if (allKeys($a, $m)) {
        dumpType([$a, $m]);
    }
    if (isKey($m)) {
        dumpType($m);
    }
    if (isKey($f)) {
        dumpType($f);
    }
    if (isKey($k)) {
        dumpType($k);
    }
}

function unpacked(?string $a, ?string $b): void
{
    if (allStrings(...[$a, $b])) {
        dumpType([$a, $b]);
    }
}

/** @phpstan-assert-if-true float $value */
function isFloat(mixed $value): bool
{
    return $value !== null;
}

/** @phpstan-assert-if-true !float $value */
function isNotFloat(mixed $value): bool
{
    return $value !== null;
}

function intIsNoFloat(int $i): void
{
    if (isFloat($i)) {
        dumpType($i);
    }
}

function intIsNeverFloat(int $i): void
{
    if (isNotFloat($i)) {
        dumpType($i);
    }
}
