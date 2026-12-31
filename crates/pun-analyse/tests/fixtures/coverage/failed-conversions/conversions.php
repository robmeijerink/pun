<?php

namespace FailedConversions;

final class Plain {}

final class Named
{
	public function __toString(): string
	{
		return 'named';
	}
}

enum Kind: string
{
	case One = 'one';
}

/**
 * @param string|array<mixed>|null $server
 * @param array<string, string> $a
 */
function conversions(string|array|null $server, array $a, Plain|string $plain, Named|string $named, Kind $kind, int $i): void
{
	echo 1;
	\PHPStan\dumpType((string) $server);
	\PHPStan\dumpType($server . ' x');
	\PHPStan\dumpType('x ' . $server);
	\PHPStan\dumpType(strval($server));
	\PHPStan\dumpType((string) $a);
	\PHPStan\dumpType((string) $plain);
	\PHPStan\dumpType($plain . ' x');
	\PHPStan\dumpType((string) $named);
	\PHPStan\dumpType($named . ' x');
	\PHPStan\dumpType($kind . ' x');
	\PHPStan\dumpType((string) $i);
	\PHPStan\dumpType("a $server");
	\PHPStan\dumpType(array_merge_recursive($a, $a));
	\PHPStan\dumpType(array_replace_recursive($a, $a));
	$s = 'a';
	$s .= $server;
	\PHPStan\dumpType($s);
}

function needs(string $s): void {}

/** @param string|array<mixed>|null $server */
function passes(string|array|null $server): void
{
	needs((string) $server);
	needs($server . ' x');
	needs(strval($server));
}

/** A benevolent union leaves its member without a string out. */
function benevolent(mixed $value): void
{
	echo 1;
	\PHPStan\dumpType('x' . str_replace('a', 'b', $value));
	\PHPStan\dumpType((string) str_replace('a', 'b', $value));
	\PHPStan\dumpType(strval(str_replace('a', 'b', $value)));
	\PHPStan\dumpType('x' . preg_replace('/a/', 'b', $value));
}

