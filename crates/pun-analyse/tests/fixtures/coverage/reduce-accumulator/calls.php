<?php

declare(strict_types=1);

namespace ReduceAccumulator;

/**
 * @template TValue
 */
final class Bag
{
	/** @param list<TValue> $items */
	public function __construct(private array $items = [])
	{
	}

	/**
	 * @template TInitial
	 * @template TReturn
	 *
	 * @param  callable(TInitial|TReturn, TValue): TReturn  $callback
	 * @param  TInitial  $initial
	 * @return TInitial|TReturn
	 */
	public function reduce(callable $callback, $initial = null)
	{
		foreach ($this->items as $item) {
			$initial = $callback($initial, $item);
		}

		return $initial;
	}
}

/** @param Bag<int> $bag */
function sum(Bag $bag): void
{
	$bag->reduce(function ($carry, $item) {
		return $carry + $item;
	}, 0);
	$bag->reduce(fn ($carry, $item) => $carry + $item, 0);
}

/** @param Bag<string> $bag */
function join(Bag $bag): void
{
	$joined = $bag->reduce(function ($carry, $item) {
		\PHPStan\dumpType($carry);

		return $carry . $item;
	}, '');
	\PHPStan\dumpType($joined);
}

/** @param Bag<int> $bag */
function kept(Bag $bag): void
{
	$last = $bag->reduce(fn ($carry, $item) => $item);
	\PHPStan\dumpType($last);
	$typed = $bag->reduce(function (int $carry, int $item): int {
		\PHPStan\dumpType($carry);

		return $carry + $item;
	}, 0);
	\PHPStan\dumpType($typed);
}

/** @param Bag<int> $bag */
function wrong(Bag $bag): void
{
	$bag->reduce(function ($carry, $item) {
		echo strlen($item);

		return 1;
	}, 0);
}

function takesInt(int $i): void
{
}

// an unresolved carry plus an `int` is a plain `float|int`, which no `int` parameter takes
/** @param Bag<int> $bag */
function passed(Bag $bag): void
{
	$bag->reduce(function ($carry, $item) {
		takesInt($carry);

		return $carry + $item;
	}, 0);
	$total = $bag->reduce(fn ($carry, $item) => $carry + $item, 0);
	takesInt($total);
}

// an unresolved carry plus a `mixed` is the benevolent `(float|int)`, which `int` takes, and never an array
/** @param Bag<mixed> $bag */
function lenient(Bag $bag): int
{
	\PHPStan\dumpType($bag->reduce(fn ($carry, $item) => $carry + $item, 0));
	\PHPStan\dumpType($bag->reduce(fn ($carry, $item) => $item - $carry, 0));
	\PHPStan\dumpType($bag->reduce(fn ($carry, $item) => $carry + 1, 0));
	\PHPStan\dumpType($bag->reduce(fn ($carry, $item) => $carry + $carry, 0));

	return $bag->reduce(fn ($carry, $item) => $carry + $item->delete(), 0);
}

// without an initial value the carry starts as the default, `null`
/** @param Bag<int> $bag */
function started(Bag $bag): void
{
	$one = $bag->reduce(function ($carry, $item) {
		\PHPStan\dumpType($carry);

		return 1;
	});
	\PHPStan\dumpType($one);
}
