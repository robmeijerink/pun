<?php

namespace Cond;

interface Arrayable
{
}

/**
 * @return ($value is array ? true : ($value is Arrayable ? true : ($value is \Traversable ? true : false)))
 */
function arrayable(mixed $value): bool
{
	return true;
}

/** @return ($value is int ? 'int' : ($value is string ? 'string' : 'other')) */
function kind(mixed $value): string
{
	return 'other';
}

/** @param iterable<int> $it */
function a(iterable $it, int|string $is, int|float $if, ?int $n, mixed $m, string|Arrayable $sa): void
{
	\PHPStan\dumpType(arrayable($it));
	\PHPStan\dumpType(arrayable($sa));
	\PHPStan\dumpType(arrayable($m));
	\PHPStan\dumpType(kind($is));
	\PHPStan\dumpType(kind($if));
	\PHPStan\dumpType(kind($n));
}
