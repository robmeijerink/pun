<?php

declare(strict_types=1);

namespace Probe;

use function PHPStan\dumpType;

/**
 * @template K of string
 */
final class Box
{
    /** @return object{K: int} */
    public function get(): object
    {
        throw new \LogicException();
    }
}

/**
 * @template K of string
 */
final class Quoted
{
    /** @return object{'K': int, "K2": string} */
    public function get(): object
    {
        throw new \LogicException();
    }
}

/**
 * @template T of string
 * @param T $name
 * @return object{T: int}
 */
function make(string $name): object
{
    throw new \LogicException($name);
}

/** @return object{T: int} */
function noTemplate(): object
{
    throw new \LogicException();
}

/**
 * @param Box<'pivot'> $pivot
 * @param Box<string> $string
 * @param Box<'a'|'b'> $either
 * @param Quoted<'pivot'> $quoted
 */
function probe(Box $pivot, Box $string, Box $either, Quoted $quoted): void
{
    dumpType($pivot->get());
    dumpType($pivot->get()->pivot);
    dumpType($string->get());
    dumpType($either->get());
    dumpType($quoted->get());
    dumpType(make('foo'));
    dumpType(make('foo')->foo);
    dumpType(noTemplate());
}
