<?php

namespace StringFunctionTypes;

/**
 * @param 'one'|'two' $a
 * @param ''|'éa'|'x y' $b
 * @param 'one'|non-empty-string $c
 */
function cases(string $a, string $b, string $c): void
{
	echo 1;
	\PHPStan\dumpType(ucfirst($a));
	\PHPStan\dumpType(lcfirst($a));
	\PHPStan\dumpType(ucfirst($b));
	\PHPStan\dumpType(ucfirst($c));
	\PHPStan\dumpType(strtoupper($a));
	\PHPStan\dumpType(strtolower('A B'));
	\PHPStan\dumpType(ucwords($b));
	\PHPStan\dumpType(strrev($a));
	\PHPStan\dumpType(mb_strtoupper($a));
	\PHPStan\dumpType(mb_strtolower('AB'));
}

/**
 * @param non-empty-string $ne
 * @param literal-string $ls
 * @param 'a%s'|'b%s' $pre
 */
function formats(string $s, int $i, float $f, string $ne, string $ls, string $pre, bool $b): void
{
	echo 1;
	\PHPStan\dumpType(sprintf('%s by %s', $s, $s));
	\PHPStan\dumpType(sprintf('(%s)', $s));
	\PHPStan\dumpType(sprintf('%s%s', $s, $s));
	\PHPStan\dumpType(sprintf('%s0', $s));
	\PHPStan\dumpType(sprintf('%s', $s));
	\PHPStan\dumpType(sprintf('%s', $ne));
	\PHPStan\dumpType(sprintf('%s', $ls));
	\PHPStan\dumpType(sprintf('%s', $i));
	\PHPStan\dumpType(sprintf('%d', $i));
	\PHPStan\dumpType(sprintf('%.2f', $f));
	\PHPStan\dumpType(sprintf('%x', $i));
	\PHPStan\dumpType(sprintf('%d%s', $i, $s));
	\PHPStan\dumpType(sprintf('%d-%d', $i, $i));
	\PHPStan\dumpType(sprintf('%.2f%s', $f, $s));
	\PHPStan\dumpType(sprintf('%5s%s', $s, $s));
	\PHPStan\dumpType(sprintf('%+d%s', $i, $s));
	\PHPStan\dumpType(sprintf("%'.10s%s", $s, $s));
	\PHPStan\dumpType(sprintf('%2$s%1$s', $s, $s));
	\PHPStan\dumpType(sprintf('100%% %s', $s));
	\PHPStan\dumpType(sprintf('%c%s', $i, $s));
	\PHPStan\dumpType(sprintf('%s%s', $ne, $s));
	\PHPStan\dumpType(sprintf('%s%s', $ne, $ne));
	\PHPStan\dumpType(sprintf($pre, $s));
	\PHPStan\dumpType(sprintf($b ? 'a%s' : '%s', $s));
	\PHPStan\dumpType(sprintf($ne, $ne));
	\PHPStan\dumpType(sprintf($s, $s));
	\PHPStan\dumpType(sprintf('%s', strtolower($s)));
	\PHPStan\dumpType(sprintf('ab %s', strtolower($s)));
	\PHPStan\dumpType(vsprintf('%s-%s', [$s, $s]));
	\PHPStan\dumpType(vsprintf('%s', [$ne]));
}
