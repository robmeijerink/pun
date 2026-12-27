<?php

declare(strict_types=1);

namespace TemplateIntersectionMembers;

use function PHPStan\dumpType;

interface Legacy {}

interface Mock extends Legacy {}

class Box {}

/**
 * @template T of object
 * @return Legacy&Mock&T
 */
function unresolved()
{
    throw new \Exception();
}

/**
 * @template T
 * @param T $value
 * @return Legacy&Mock&T
 */
function resolved($value)
{
    throw new \Exception();
}

/**
 * @template T
 * @return Mock&T
 */
function unresolvedMixed()
{
    throw new \Exception();
}

function check(Legacy $legacy, Mock $mock, Box $box): void
{
    dumpType(unresolved());
    dumpType(resolved($legacy));
    dumpType(resolved($mock));
    dumpType(resolved($box));
    dumpType(unresolvedMixed());
}
