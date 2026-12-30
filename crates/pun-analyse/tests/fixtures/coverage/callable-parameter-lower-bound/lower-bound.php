<?php

namespace CallableParameterLowerBound;

use function PHPStan\Testing\assertType;

/**
 * @template T
 * @param callable(T): void $sink
 * @param T $value
 * @return T
 */
function pass(callable $sink, $value)
{
	$sink($value);
	return $value;
}

/**
 * @template T
 * @param callable(callable(): T): T $closure
 * @return T
 */
function bar(callable $closure)
{
	throw new \Exception();
}

/**
 * @template T
 * @param callable(T): void $sink
 * @return T
 */
function sinkType(callable $sink)
{
	throw new \Exception();
}

/**
 * @param callable(callable(): int): string $callable
 * @param callable(string): void $sink
 */
function test(callable $callable, callable $sink, int $i): void
{
	assertType('string', bar($callable));
	assertType('int', pass($sink, $i));
	assertType('string', sinkType($sink));
}
