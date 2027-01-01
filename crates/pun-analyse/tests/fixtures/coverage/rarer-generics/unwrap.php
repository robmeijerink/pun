<?php

namespace Unwrap;

/**
 * @template TKey of array-key
 * @template TValue
 */
class Bag
{
	/**
	 * @template TUnwrapKey of array-key
	 * @template TUnwrapValue
	 *
	 * @param  array<TUnwrapKey, TUnwrapValue>|static<TUnwrapKey, TUnwrapValue>  $value
	 * @return array<TUnwrapKey, TUnwrapValue>
	 */
	public static function unwrap($value): array
	{
		return [];
	}
}

/** @param Bag<int, string> $bag */
function a(Bag $bag): void
{
	\PHPStan\dumpType($bag::unwrap($bag));
	\PHPStan\dumpType(Bag::unwrap($bag));
	\PHPStan\dumpType($bag::unwrap(['x']));
	\PHPStan\dumpType($bag->unwrap($bag));
}
