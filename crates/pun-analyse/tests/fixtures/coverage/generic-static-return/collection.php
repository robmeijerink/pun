<?php declare(strict_types = 1);

namespace GenericStaticReturn;

use function PHPStan\dumpType;

/**
 * @template TKey of array-key
 * @template TValue
 */
trait Maps
{
	/**
	 * @template TK of array-key
	 * @template TV
	 *
	 * @param callable(TValue): array<TK, TV> $callback
	 * @return static<TK, TV>
	 */
	public function flat(callable $callback): static
	{
		return $this;
	}
}

/**
 * @template TKey of array-key
 * @template TValue
 */
final class Items
{
	/** @use Maps<TKey, TValue> */
	use Maps;
}

/** @param Items<int, int> $items */
function f(Items $items, mixed $value): void
{
	dumpType($items->flat(fn (int $i) => ['a' => 'x']));
	echo count([$items->flat(fn (int $i) => $value)]);
}

/** @template TGet */
final class Attribute
{
	/**
	 * @param callable(mixed): TGet $get
	 * @return Attribute<TGet>
	 */
	public static function get(callable $get): Attribute
	{
		return new Attribute();
	}
}

// the declaring class of a static call has its type arguments
function read(): void
{
	echo count([Attribute::get(1)]);
}

