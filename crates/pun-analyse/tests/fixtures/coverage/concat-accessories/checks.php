<?php

// The messages and the always-true or always-false comparisons that read a concatenation's type.

namespace ConcatAccessories;

use function PHPStan\dumpType;

/**
 * @template T of int
 * @template F of float
 * @template N of 5|7
 * @param T $int
 * @param F $float
 * @param N $digit
 */
function templates($int, $float, $digit, int $plain): void
{
    dumpType($int . 'x');
    dumpType($int . '');
    dumpType($int . '1.5');
    dumpType($float . '');
    dumpType((string) $float);
    dumpType(strval($int));
    dumpType($plain . $int);
    dumpType($plain . $digit);
    dumpType($digit . 'x');
}

function comparisons(int $int, float $float, string $string): void
{
    echo $string;
    if ($int . '' === '') {
    }
    if ($int . '' === '0') {
    }
    if ($int . '' === '05') {
    }
    if ($int . '' === '1E5') {
    }
    if ($int . '5' === '15') {
    }
    if ($int . '5' === '1x5') {
    }
    if ($int . 'X' === '5X') {
    }
    if ($int . 'X' === '5x') {
    }
    if ($int . ':' . $int === '1:2') {
    }
    if ($float . '' === '1.5') {
    }
    if ((string) $float === '1.0E+25') {
    }
    if ((string) $float === '1.0e+25') {
    }
    if ((string) $float === '') {
    }
    if (strval($float) === '') {
    }
    if ($string . $int === $string) {
    }
}

/**
 * @param lowercase-string $lower
 * @param uppercase-string $upper
 * @param numeric-string $numeric
 */
function wants(string $lower, string $upper, string $numeric): void
{
}

function arguments(int $int, float $float, string $string): void
{
    wants($int . 'x', $int . 'X', $int . '5');
    wants($int . 'X', $int . 'x', $int . 'x');
    wants($float . '', $float . '', $float . '');
    wants($string . '5', $string . '5', $string . '5');
    dumpType(($int . '5') + 1);
    dumpType(($float . '') * 2);
}

/** @return numeric-string */
function digit(int $int): string
{
    return $int . '5';
}

/** @return numeric-string */
function letter(int $int): string
{
    return $int . 'x';
}

/** @return numeric-string|null */
function nullable(?float $float): ?string
{
    return $float === null ? null : (string) $float;
}

/** @return lowercase-string */
function exponent(float $float): string
{
    return (string) $float;
}

function callbacks(int $int, float $float): void
{
    dumpType(array_map('strval', [1, 2]));
    dumpType(array_map(strval(...), [1.5, 2.5]));
    dumpType(\strval(value: $float));
    dumpType("$float");
    dumpType("$int");
}

function loops(int $int): void
{
    $string = '0';
    while (rand(0, 1)) {
        $string .= $int;
    }
    dumpType($string);
    $chain = '5';
    $chain .= rand(0, 300);
    $chain .= rand(0, 300);
    dumpType($chain);
    $chain = '5';
    $chain .= rand(0, 300) . rand(0, 300);
    dumpType($chain);
}
