<?php

declare(strict_types=1);

namespace ConditionalNever;

final class User
{
	public string $name = '';
}

/**
 * @template TValue
 * @param TValue $condition
 * @return ($condition is true ? never : ($condition is non-empty-mixed ? never : TValue))
 */
function fail_if(mixed $condition): mixed
{
	if ($condition) {
		throw new \Exception();
	}

	return $condition;
}

/**
 * @template TValue
 * @param TValue $condition
 * @return ($condition is false ? never : ($condition is non-empty-mixed ? TValue : never))
 */
function fail_unless(mixed $condition): mixed
{
	if (! $condition) {
		throw new \Exception();
	}

	return $condition;
}

/** @return ($c is false ? never : void) */
function unless_false(mixed $c): void
{
	if ($c === false) {
		throw new \Exception();
	}
}

/** @return ($c is null ? never : void) */
function unless_null(mixed $c): void
{
	if ($c === null) {
		throw new \Exception();
	}
}

/** @return ($c is not null ? never : void) */
function unless_not_null(mixed $c): void
{
	if ($c !== null) {
		throw new \Exception();
	}
}

/** @return ($c is User ? void : never) */
function only_user(mixed $c): void
{
	if (! $c instanceof User) {
		throw new \Exception();
	}
}

/** @return ($c is non-empty-mixed ? never : void) */
function only_empty(mixed $c): void
{
	if ($c) {
		throw new \Exception();
	}
}

final class Guard
{
	/** @return ($c is true ? never : void) */
	public function stop(bool $c): void
	{
		if ($c) {
			throw new \Exception();
		}
	}

	/** @return ($c is true ? never : void) */
	public static function halt(bool $c): void
	{
		if ($c) {
			throw new \Exception();
		}
	}
}

function conditions(?User $a, ?User $b, ?User $c, ?User $d, ?User $e): void
{
	fail_if($a === null);
	\PHPStan\dumpType($a);
	echo $a->name;
	fail_if(is_null($b));
	\PHPStan\dumpType($b);
	fail_unless($c instanceof User);
	\PHPStan\dumpType($c);
	unless_false($d !== null);
	\PHPStan\dumpType($d);
	$kept = fail_if($e === null);
	\PHPStan\dumpType($e);
}

function variables(?User $a, ?User $b, ?User $c, ?User $d, mixed $e, ?User $f, ?User $g): void
{
	fail_if($a);
	\PHPStan\dumpType($a);
	fail_unless($b);
	\PHPStan\dumpType($b);
	unless_null($c);
	\PHPStan\dumpType($c);
	unless_not_null($d);
	\PHPStan\dumpType($d);
	only_user($e);
	\PHPStan\dumpType($e);
	unless_false($f);
	\PHPStan\dumpType($f);
	only_empty($g);
	\PHPStan\dumpType($g);
}

function methods(Guard $guard, ?User $a, ?User $b, ?User $c): void
{
	$guard->stop($a === null);
	\PHPStan\dumpType($a);
	Guard::halt($b === null);
	\PHPStan\dumpType($b);
	$guard->stop(c: $c === null);
	\PHPStan\dumpType($c);
}

/** @return ($c is true ? never : bool) */
function check(mixed $c): bool
{
	if ($c) {
		throw new \Exception();
	}

	return rand() > 0;
}

// only a call used as a statement says what its argument is
function inCondition(?User $user): void
{
	if (check($user === null)) {
		\PHPStan\dumpType($user);
	}
	\PHPStan\dumpType($user);
}

// a bare value being truthy tells nothing this way
function bare(?User $a, bool $x, ?User $b, string|false $s, ?string $t, ?User $c): void
{
	fail_unless($a && $x);
	\PHPStan\dumpType($a);
	fail_if(! $b);
	\PHPStan\dumpType($b);
	fail_if(! $s);
	\PHPStan\dumpType($s);
	fail_if(empty($t));
	\PHPStan\dumpType($t);
}

// a comparison, a call and a falsy value do
function told(?User $a, bool $x, ?User $b, ?User $c): void
{
	fail_if($a === null || $x);
	\PHPStan\dumpType($a);
	\PHPStan\dumpType($x);
	fail_if(! is_null($b));
	\PHPStan\dumpType($b);
	fail_unless(isset($c));
	\PHPStan\dumpType($c);
}

// a disjunction with a bare value says nothing later either, while `(bool)` does
function either(?int $a, ?int $b, ?int $c, ?int $d): void
{
	fail_unless($a || $b);
	\PHPStan\dumpType($a);
	if (! $a) {
		\PHPStan\dumpType($b);
	}
	fail_unless($c === 1 || $d);
	if ($c !== 1) {
		\PHPStan\dumpType($d);
	}
	fail_unless((bool) $c);
	\PHPStan\dumpType($c);
}

// a comparison narrows, however loose
function compared(int $a, int $b, ?string $c, ?User $d): void
{
	fail_if($a == false);
	\PHPStan\dumpType($a);
	fail_unless($b != 0);
	\PHPStan\dumpType($b);
	fail_if($c == null);
	\PHPStan\dumpType($c);
	fail_if($d != null && $a > 0);
	\PHPStan\dumpType($d);
}

/** @return ($condition is non-empty-mixed ? never : void) */
function fail_if_filled(mixed $condition): void
{
	if ($condition) {
		throw new \RuntimeException();
	}
}

// `non-empty-mixed` narrows the argument, not what a condition is made of
function filled(?int $a, ?User $b): void
{
	fail_if_filled($a);
	\PHPStan\dumpType($a);
	fail_if_filled($b === null);
	\PHPStan\dumpType($b);
}
