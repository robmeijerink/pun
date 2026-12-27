<?php

declare(strict_types=1);

namespace MixedUnionIntersectionTags;

use function PHPStan\dumpType;

interface A {}

interface B {}

interface C {}

final class Foo {}

/**
 * @param A|B&C $unionThenIntersection
 * @param A&B|C $intersectionThenUnion
 * @param (A&B)|C $parenthesizedLeft
 * @param A|(B&C) $parenthesizedRight
 * @param array<A|B&C> $insideGeneric
 */
function params($unionThenIntersection, $intersectionThenUnion, $parenthesizedLeft, $parenthesizedRight, $insideGeneric): void
{
    dumpType($unionThenIntersection);
    dumpType($intersectionThenUnion);
    dumpType($parenthesizedLeft);
    dumpType($parenthesizedRight);
    dumpType($insideGeneric);
}

/**
 * @return A|B&C
 */
function returned()
{
    throw new \Exception();
}

/**
 * @template T of object
 * @param array<class-string<T>|T|A&B|array<T>> $args
 * @return T
 */
function mock(...$args)
{
    throw new \Exception();
}

function check(): void
{
    dumpType(returned());
    dumpType(mock(Foo::class));
}
