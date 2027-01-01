<?php

namespace When;

final class Invokable
{
	public function __invoke(): string
	{
		return 'Taylor';
	}
}

class Query
{
	/**
	 * @template TWhenParameter
	 * @template TWhenReturnType
	 *
	 * @param  (\Closure($this): TWhenParameter)|TWhenParameter|null  $value
	 * @param  (callable($this, TWhenParameter): TWhenReturnType)|null  $callback
	 * @return $this|TWhenReturnType
	 */
	public function when($value = null, ?callable $callback = null)
	{
		return $this;
	}
}

function a(Query $q): void
{
	$q->when(function ($query) {
		\PHPStan\dumpType($query);

		return 14;
	}, function ($query, $count) {
		\PHPStan\dumpType($query);
		\PHPStan\dumpType($count);
	});
	$q->when(fn () => 'Taylor', function ($query, $name) {
		\PHPStan\dumpType($name);
	});
	$q->when(new Invokable(), function ($query, $param) {
		\PHPStan\dumpType($param);
	});
}
