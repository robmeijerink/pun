<?php

namespace TemplateArgumentMembers;

use function PHPStan\dumpType;

/**
 * @template W
 * @param iterable<array-key, W>|W $value
 * @return W
 */
function iterableOr($value)
{
    throw new \Exception();
}

/**
 * @template W
 * @param list<W>|W $value
 * @return W
 */
function listOr($value)
{
    throw new \Exception();
}

/**
 * @template W
 * @param W|null $value
 * @return W
 */
function nullOr($value)
{
    throw new \Exception();
}

/**
 * @template A of int
 * @template B of array<string, string>|int
 * @template C of list<int>|string|null
 * @template D of \DateTime|\ArrayObject<int, string>
 * @template E
 * @template F of iterable<array-key, int>|int
 * @param A $a
 * @param B $b
 * @param C $c
 * @param D $d
 * @param E $e
 * @param F $f
 * @param array<A>|F $g
 */
function templates($a, $b, $c, $d, $e, $f, $g): void
{
    dumpType(iterableOr($a));
    dumpType(iterableOr($b));
    dumpType(iterableOr($c));
    dumpType(iterableOr($d));
    dumpType(iterableOr($e));
    dumpType(iterableOr($f));
    dumpType(iterableOr($g));
    dumpType(listOr($a));
    dumpType(listOr($b));
    dumpType(listOr($c));
    dumpType(listOr($e));
    dumpType(listOr($f));
    dumpType(nullOr($a));
    dumpType(nullOr($b));
}
