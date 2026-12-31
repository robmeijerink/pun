<?php

namespace Str;

/**
 * @param  string|iterable<string>  $needles
 * @return ($needles is array{} ? false : ($haystack is non-empty-string ? bool : false))
 *
 * @phpstan-assert-if-true =non-empty-string $haystack
 */
function starts(string $haystack, string|iterable $needles): bool { return true; }

/**
 * @return ($haystack is non-empty-string ? bool : true)
 *
 * @phpstan-assert-if-false =non-empty-string $haystack
 */
function doesnt(string $haystack): bool { return true; }

/** @phpstan-assert-if-true =int $v */
function isInt(mixed $v): bool { return true; }

function a(string $any): void
{
	if (starts('Taylor', [])) { echo 1; }
	if (starts('', 'T')) { echo 2; }
	echo starts('x', []) ? 'a' : 'b';
	if (doesnt('')) { echo 3; }
	if (isInt('a')) { echo 4; }
	if (isInt(1)) { echo 5; }
	if (starts($any, 'a')) {
		\PHPStan\dumpType($any);
		if (starts($any, 'a')) { echo 6; }
	}
}
