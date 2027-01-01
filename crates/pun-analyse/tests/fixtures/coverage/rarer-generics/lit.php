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

/** @template T */
class Held
{
	/** @param T $item */
	public function __construct(mixed $item)
	{
	}
}

enum Color
{
	case Red;
	case Blue;
}

// only a value that is constant as a whole is generalized
function mixedUp(int $i, string $s, bool $b, float $f): void
{
	\PHPStan\dumpType(new Held(rand() > 0 ? 'a' : $i));
	\PHPStan\dumpType(new Held($b ? 'a' : 'b'));
	\PHPStan\dumpType(new Held($b ? 1 : null));
	\PHPStan\dumpType(new Held($b ? $s : 2));
	\PHPStan\dumpType(new Held([1, 2]));
	\PHPStan\dumpType(new Held($b ? Color::Red : 'x'));
	\PHPStan\dumpType(new Held($b ? true : $f));
	\PHPStan\dumpType(new Box(['a' => 'x', 'b' => $i]));
}
