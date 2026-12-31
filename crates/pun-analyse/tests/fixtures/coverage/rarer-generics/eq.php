<?php

namespace Eq;

/** @phpstan-assert-if-true !=string $v */
function t1(mixed $v): bool { return true; }

/**
 * @phpstan-assert-if-true !=null|'' $v
 * @phpstan-assert-if-false !=numeric|bool $v
 */
function filled(mixed $v): bool { return true; }

/**
 * @phpstan-assert-if-false !=null|'' $v
 * @phpstan-assert-if-true !=numeric|bool $v
 */
function blank(mixed $v): bool { return true; }

function a(int|string $x, bool|float|int|string|null $v, bool|float|int|string|null $w, string $s, ?int $n): void
{
	if (t1($x)) {
		\PHPStan\dumpType($x);
	} else {
		\PHPStan\dumpType($x);
	}
	if (filled($v)) {
		\PHPStan\dumpType($v);
	} else {
		\PHPStan\dumpType($v);
	}
	\PHPStan\dumpType($v);
	if (blank($w)) {
		\PHPStan\dumpType($w);
	} else {
		\PHPStan\dumpType($w);
	}
	if (! filled($s)) {
		\PHPStan\dumpType($s);
	}
	if (blank($n)) {
		return;
	}
	\PHPStan\dumpType($n);
}

// the two checks in a row: what is left of the first is one `scalar` to Mago
function merged(bool|float|int|string|null $v): void
{
	if (filled($v)) {
		\PHPStan\dumpType($v);
	} else {
		\PHPStan\dumpType($v);
	}
	\PHPStan\dumpType($v);
	if (blank($v)) {
		\PHPStan\dumpType($v);
	} else {
		\PHPStan\dumpType($v);
	}
}
