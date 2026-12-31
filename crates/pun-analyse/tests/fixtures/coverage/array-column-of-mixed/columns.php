<?php

namespace ArrayColumnOfMixed;

/**
 * @param array<mixed> $explicit
 * @param list<mixed> $pages
 */
function columns(mixed $value, array $native, array $explicit, array $pages, ?string $key): void
{
	echo 1;
	\PHPStan\dumpType(array_column($native['artist'], 'name'));
	\PHPStan\dumpType(array_column($native, 'name'));
	\PHPStan\dumpType(array_column($explicit, 'name'));
	\PHPStan\dumpType(array_column($native, 'name', 'id'));
	\PHPStan\dumpType(array_column($value, 'name'));
	\PHPStan\dumpType(array_column($value, null));
	\PHPStan\dumpType(array_column($value, 'name', 'id'));
	\PHPStan\dumpType(array_column($value, 'name', null));
	\PHPStan\dumpType(array_column($value, $key));
	\PHPStan\dumpType(array_map(static fn (array $page): array => array_column($page['artist'], 'name'), $pages));
}
