<?php declare(strict_types = 1);

namespace NamedArgumentSkipsDefault;

use function PHPStan\dumpType;

final class Uri
{
}

/**
 * @template TValue
 * @template TFallback
 *
 * @param callable(): TValue $callback
 * @param (callable(\Throwable): TFallback)|TFallback $rescue
 * @param bool|callable(\Throwable): bool $report
 * @return TValue|TFallback
 */
function rescue(callable $callback, $rescue = null, $report = true)
{
	return $callback();
}

final class Box
{
	/**
	 * @template T
	 *
	 * @param T $fallback
	 * @return T
	 */
	public function pick(mixed $fallback = 'none', bool $flag = true): mixed
	{
		return $flag ? $fallback : $fallback;
	}
}

function skipped(): void
{
	dumpType(rescue(fn () => new Uri(), report: false));
	dumpType(rescue(report: false, callback: fn () => new Uri()));
	dumpType(rescue(fn () => new Uri()));
	dumpType(rescue(fn () => new Uri(), null, false));
	dumpType((new Box())->pick(flag: false));
	dumpType((new Box())->pick());
	dumpType((new Box())->pick(1));
}
