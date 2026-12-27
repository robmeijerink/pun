<?php declare(strict_types=1);

namespace SpaceshipTypes;

/**
 * @param 1|2 $oneOrTwo
 * @param int<5, 10> $high
 * @param int<0, 3> $low
 */
function check(int $a, int $b, float $f, int $oneOrTwo, int $high, int $low): void
{
    \PHPStan\dumpType($a <=> $b);
    \PHPStan\dumpType($f <=> $a);
    \PHPStan\dumpType(1.5 <=> 1);
    \PHPStan\dumpType($oneOrTwo <=> 2);
    \PHPStan\dumpType($high <=> $low);
    \PHPStan\dumpType(fn (int $x, int $y): int => $x <=> $y);
}

/**
 * @param 1|2|3 $x
 * @param int<5, 10> $high
 * @param int<0, 3> $low
 * @param 'a'|'b'|null $s
 * @param list<int> $list
 */
function constants(int $x, int $high, int $low, ?string $s, bool $b, array $list, mixed $m): void
{
    \PHPStan\dumpType($x <=> 2);
    \PHPStan\dumpType(null <=> '0');
    \PHPStan\dumpType('abc' <=> 1);
    \PHPStan\dumpType(1.5 <=> '1.5');
    \PHPStan\dumpType('10' <=> '9');
    \PHPStan\dumpType('10' <=> '9a');
    \PHPStan\dumpType(' 1' <=> 1.0);
    \PHPStan\dumpType('1e1' <=> '10');
    \PHPStan\dumpType('abc' <=> 1.5);
    \PHPStan\dumpType($s <=> 'a');
    \PHPStan\dumpType($b <=> 0);
    \PHPStan\dumpType($m <=> 1);
    \PHPStan\dumpType(true <=> null);
    \PHPStan\dumpType(false <=> '0');
    \PHPStan\dumpType(\NAN <=> 1);
    \PHPStan\dumpType(1 <=> \NAN);
    \PHPStan\dumpType(\SpaceshipTypes\Box::class <=> 'SpaceshipTypes\Box');
    if (($high <=> $low) === 1) {
        \PHPStan\dumpType($high);
    }
    $r = $high <=> $low;
    if ($r === 1) {
    } elseif ($r === 0) {
    } else {
        \PHPStan\dumpType($r);
    }
    usort($list, fn (int $p, int $q): int => $p <=> $q);
    usort($list, static function (int $p, int $q): int {
        return $q <=> $p;
    });
}

/**
 * @template T of 1|2
 * @param T $t
 * @param int<0, 200> $wide
 */
function templates(int $t, int $wide): void
{
    \PHPStan\dumpType($t <=> 1);
    \PHPStan\dumpType($wide <=> 1);
}

final class Box
{
}

/** @return int<-1, 1> */
function range(int $a, int $b): int
{
    return $a <=> $b;
}

/** @return -1|0|1 */
function signs(int $a, int $b): int
{
    return $a <=> $b;
}

/** @return -1|1 */
function noZero(int $a, int $b): int
{
    return $a <=> $b;
}

/** @return 0|1 */
function nonNegative(int $a): int
{
    return $a <=> 0;
}

function plain(int $a, int $b): int
{
    return $a <=> $b;
}

/** @return positive-int */
function greater(): int
{
    return 2 <=> 1;
}

/** @return 1 */
function less(): int
{
    return 1 <=> 2;
}
