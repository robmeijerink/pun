<?php declare(strict_types = 1);

namespace OptionalKeys;

use function PHPStan\dumpType;

final class Box
{
	public function size(): int
	{
		return 1;
	}
}

function takesBool(bool $value): bool
{
	return $value;
}

/**
 * @param array{a?: bool, b: bool} $flags
 * @param array{a?: bool, b?: bool} $either
 * @param 'a'|'b' $key
 * @param array{0: int, 1?: int} $pair
 * @param list{0: int, 1?: string} $list
 * @param list<int> $numbers
 * @param array{outer?: array{inner: bool}} $nested
 */
function types(array $flags, array $either, string $key, string $name, array $pair, array $list, array $numbers, int $i, array $nested): bool
{
	dumpType($flags['a']);
	dumpType($either[$key]);
	dumpType($either[$name]);
	dumpType($pair[1]);
	dumpType($list[1]);
	dumpType($list[$i]);
	dumpType($numbers[3]);
	dumpType($nested['outer']['inner']);
	dumpType($list[1] ?? 'none');
	$value = $flags['a'];
	dumpType($value);

	return $value;
}

/**
 * @param array{a?: bool, b: bool} $flags
 * @param array{a?: bool, b?: bool} $either
 * @param 'a'|'b' $key
 */
function conditions(array $flags, array $either, string $key): int
{
	if ($flags['a'] && $flags['b']) {
		return 1;
	}
	if ($either[$key]) {
		return 2;
	}

	return !$flags['a'] ? 3 : 4;
}

/**
 * @param array{box?: Box} $boxes
 */
function call(array $boxes): int
{
	return $boxes['box']->size();
}

/**
 * @param array{a?: bool, b: bool} $flags
 */
function returned(array $flags): bool
{
	return $flags['a'];
}

/**
 * @param array{a?: bool, b: bool} $flags
 */
function argument(array $flags): bool
{
	return takesBool($flags['a']);
}

function comparedWithNull(bool $either): bool
{
	$flags = ['b' => true];
	if ($either) {
		$flags['a'] = false;
	}

	return $flags['a'] === null;
}

/**
 * @param array{n?: int} $counts
 */
function arithmetic(array $counts): int
{
	return $counts['n'] + 1;
}

/**
 * @param array{items?: list<int>} $bag
 */
function iterated(array $bag): int
{
	$sum = 0;
	foreach ($bag['items'] as $item) {
		$sum += $item;
	}

	return $sum;
}

/**
 * @param array{a?: bool, b: bool} $flags
 */
function guarded(array $flags): bool
{
	return isset($flags['a']) && $flags['a'];
}
