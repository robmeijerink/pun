<?php declare(strict_types=1);

// A decimal-int-string array key is an int key (`AccessoryDecimalIntegerStringType::toArrayKey()`); a numeric-string
// key may be one (`int|numeric-string`), and any other string key stays a string.

namespace DecimalIntStringKeys;

use function PHPStan\dumpType;

/** @param array<int, bool> $ints */
function takes(array $ints): void {}

/**
 * @param numeric-string $numeric
 * @param decimal-int-string $decimal
 * @param non-decimal-int-string $nonDecimal
 * @param list<decimal-int-string> $decimals
 * @param list<numeric-string> $numerics
 * @param list<int> $ints
 */
function keys(int $i, string $q, string $numeric, string $decimal, string $nonDecimal, array $decimals, array $numerics, array $ints): void
{
    $a = []; $a[(string) $i] = true; takes($a);
    $b = []; $b[$i . ''] = true; takes($b);
    takes([(string) $i => true]);
    takes(["$i" => true]);
    takes([$decimal => true]);
    $e = ['x' => 1]; $e["$i"] = 2; dumpType($e);
    $g = []; $g["$i"]['n'] = 1; dumpType($g);
    $s = []; $s[(string) $i] = true; $s[] = false; dumpType($s);
    $x = [1 => 'a']; $x[(string) $i] = 'b'; dumpType($x);
    foreach ([(string) $i => 1] as $k => $v) { dumpType($k); }

    $n = []; $n[$numeric] = true; dumpType($n);
    takes($n);
    $c = []; $c["$i$q"] = true; dumpType($c);
    dumpType([$numeric => 1]);
    $nd = []; $nd[$nonDecimal] = true; dumpType($nd);
    $u = []; $u[$q] = true; dumpType($u);

    dumpType(array_flip($decimals));
    dumpType(array_flip($numerics));
    dumpType(array_combine($decimals, $ints));
    dumpType(array_combine($numerics, $ints));
    dumpType(array_fill_keys($decimals, true));
}

/**
 * @param array<decimal-int-string, int> $decimalKeys
 * @param array<numeric-string, int> $numericKeys
 * @param array<non-decimal-int-string, int> $otherKeys
 */
function phpdoc(array $decimalKeys, array $numericKeys, array $otherKeys): void
{
    dumpType($decimalKeys);
    dumpType($numericKeys);
    dumpType($otherKeys);
    takes($decimalKeys);
}
