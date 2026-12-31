<?php

namespace Lit;

/**
 * @template TKey of array-key
 * @template TValue
 */
class Box
{
	/** @param iterable<TKey, TValue> $items */
	public function __construct(iterable $items = [])
	{
	}
}

/** @template T */
class One
{
	/** @param T $item */
	public function __construct(mixed $item)
	{
	}
}

final class User
{
}

function a(): void
{
	\PHPStan\dumpType(new Box(['name' => 'Taylor', 'age' => 25, 'user' => new User()]));
	\PHPStan\dumpType(new Box(['name' => 'Taylor']));
	\PHPStan\dumpType(new Box(['age' => 25]));
	\PHPStan\dumpType(new Box(['a' => 'x', 'b' => 'y']));
	\PHPStan\dumpType(new Box(['a' => 'x', 'b' => 2]));
	\PHPStan\dumpType(new Box(['a' => 'x', 'b' => null]));
	\PHPStan\dumpType(new Box(['a' => true, 'b' => false]));
	\PHPStan\dumpType(new Box(['a' => [1], 'b' => 'z']));
	\PHPStan\dumpType(new One(rand() > 0 ? 'a' : new User()));
	\PHPStan\dumpType(new One(rand() > 0 ? 'a' : 'b'));
	\PHPStan\dumpType(new One(5));
}
