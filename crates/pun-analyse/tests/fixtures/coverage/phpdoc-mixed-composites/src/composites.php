<?php declare(strict_types = 1);

namespace PhpdocMixedComposites;

interface A {}
interface B {}
interface C {}

/**
 * @param A|B&C $mixed
 * @param A&B|C $mixed2
 */
function f($mixed, $mixed2): void
{
    \PHPStan\dumpType($mixed);
    \PHPStan\dumpType($mixed2);
}

/**
 * @param A|(B&C) $grouped
 * @param (A&B)|C $grouped2
 * @param ?A $nullable
 * @param A|B|C $union
 * @param A&B&C $intersection
 */
function controls($grouped, $grouped2, $nullable, $union, $intersection): void
{
    \PHPStan\dumpType($grouped);
    \PHPStan\dumpType($grouped2);
    \PHPStan\dumpType($nullable);
    \PHPStan\dumpType($union);
    \PHPStan\dumpType($intersection);
}

/**
 * @param ?A|B $n1
 * @param A|?B $n2
 * @param ?A&B $n3
 */
function nullables($n1, $n2, $n3): void
{
    \PHPStan\dumpType($n1);
    \PHPStan\dumpType($n2);
    \PHPStan\dumpType($n3);
}

/**
 * @param A|B&C $native
 */
function native(A $native): void
{
    \PHPStan\dumpType($native);
}

/**
 * @param A|
 *   B&C $multi
 * @param (
 *   A|
 *   B&C
 * ) $multiParen
 * @param (A
 *   &B) $multiParen2
 */
function multi($multi, $multiParen, $multiParen2): void
{
    \PHPStan\dumpType($multi);
    \PHPStan\dumpType($multiParen);
    \PHPStan\dumpType($multiParen2);
}

/**
 * @param \Closure(): A&B $c1
 * @param \Closure(): A|B $c2
 * @param \Closure(A|B&C): void $c3
 * @param \Closure(): (A|B&C) $c4
 * @param callable(): ?A $c5
 * @param callable(): A|B&C $c6
 */
function callables($c1, $c2, $c3, $c4, $c5, $c6): void
{
    \PHPStan\dumpType($c1);
    \PHPStan\dumpType($c2);
    \PHPStan\dumpType($c3);
    \PHPStan\dumpType($c4);
    \PHPStan\dumpType($c5);
    \PHPStan\dumpType($c6);
}

/**
 * @param array<A|B&C> $g1
 * @param array{a: A|B&C} $s1
 * @param array{a: A&B|C, b: int} $s2
 * @param list<(A&B)|C> $g2
 */
function generics($g1, $s1, $s2, $g2): void
{
    \PHPStan\dumpType($g1);
    \PHPStan\dumpType($s1);
    \PHPStan\dumpType($s2);
    \PHPStan\dumpType($g2);
}

/**
 * @template T
 * @param T $v
 * @return (T is A ? A|B&C : C)
 */
function cond1($v) { return $v; }

/**
 * @template T
 * @param T $v
 * @return (T is A ? B : A|B&C)
 */
function cond2($v) { return $v; }

/**
 * @template T
 * @param T $v
 * @return (T is A|B&C ? B : C)
 */
function cond3($v) { return $v; }

/**
 * @return A|B&C
 */
function ret1() { throw new \Exception(); }

/**
 * @return A|B &C
 */
function ret2() { throw new \Exception(); }

/** @var A|B&C $x */
$x = null;
\PHPStan\dumpType($x);

function use_conds(A $a): void
{
    \PHPStan\dumpType(cond1($a));
    \PHPStan\dumpType(cond2($a));
    \PHPStan\dumpType(cond3($a));
    \PHPStan\dumpType(ret1());
    \PHPStan\dumpType(ret2());
}
