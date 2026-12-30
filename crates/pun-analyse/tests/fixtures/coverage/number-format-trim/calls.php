<?php

declare(strict_types=1);

namespace NumberFormatTrim;

/**
 * @param numeric-string $n
 * @param lowercase-string $low
 * @param uppercase-string $up
 * @param class-string $class
 */
function f(float $f, string $s, string $n, string $low, string $up, ?string $dec, string $class): void
{
    \PHPStan\dumpType(number_format($f));
    \PHPStan\dumpType(number_format($f, 2));
    \PHPStan\dumpType(number_format($f, 2, '.', ''));
    \PHPStan\dumpType(number_format($f, 2, '', ''));
    \PHPStan\dumpType(number_format($f, 2, null, ''));
    \PHPStan\dumpType(number_format($f, 2, ',', ''));
    \PHPStan\dumpType(number_format($f, 2, '.', ' '));
    \PHPStan\dumpType(number_format($f, 2, $dec, ''));
    \PHPStan\dumpType(trim($s));
    \PHPStan\dumpType(trim($n));
    \PHPStan\dumpType(trim($n, ' €'));
    \PHPStan\dumpType(trim($n, '0'));
    \PHPStan\dumpType(rtrim($n, ' '));
    \PHPStan\dumpType(ltrim($n, ' '));
    \PHPStan\dumpType(trim($low));
    \PHPStan\dumpType(trim($up, 'x'));
    \PHPStan\dumpType(trim(' ab ', ' '));
    \PHPStan\dumpType(rtrim('ab  ', ' '));
    \PHPStan\dumpType(trim($s, $s));
    \PHPStan\dumpType(trim('abcxyzcba', 'a..c'));
    \PHPStan\dumpType(trim('..a..', 'a..'));
    \PHPStan\dumpType(ltrim($class, '\\'));
    \PHPStan\dumpType(rtrim($class, '\\'));
    \PHPStan\dumpType(chop($n, ' '));
    $price = trim(number_format($f, 2, '.', ''), " \t€");
    if ($price !== '') {
        echo $price;
    }
    \PHPStan\dumpType(chop('  ab ', ' '));
    \PHPStan\dumpType(rtrim('  ab ', ' '));
    \PHPStan\dumpType(ltrim(\ArrayObject::class, 'A'));
    \PHPStan\dumpType(trim(\ArrayObject::class, 'At'));
    \PHPStan\dumpType(trim(\ArrayObject::class));
}
