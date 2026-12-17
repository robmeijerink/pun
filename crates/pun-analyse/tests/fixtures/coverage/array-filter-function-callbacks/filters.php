<?php

declare(strict_types=1);

namespace ArrayFilterFunctionCallbacks;

use function PHPStan\dumpType;

/** @param array<string, mixed> $config */
function existingFiles(array $config): int
{
    $paths = [$config['first'], $config['second']];
    $existing = array_filter($paths, is_file(...));
    dumpType($existing);

    if ($existing !== [] && count($existing) !== 2) {
        return -1;
    }

    return $existing === [] ? 0 : 2;
}

/** @param list<string> $paths */
function typed(array $paths): void
{
    dumpType(array_filter($paths, is_file(...)));
    dumpType(array_filter($paths, 'is_dir'));
    dumpType(array_filter($paths, file_exists(...)));
    // PHPStan's stubs/file.stub narrows these to non-empty-string
    dumpType(array_filter($paths, is_readable(...)));
    dumpType(array_filter($paths, 'is_writable'));
    // a single type assertion still narrows, and drops what it rules out
    dumpType(array_filter($paths, is_numeric(...)));
}

/** @param list<mixed> $paths */
function closure(array $paths): void
{
    dumpType(array_filter($paths, static fn (mixed $path): bool => is_string($path) && is_file($path)));
}

function conditions(mixed $value, string $path): void
{
    if (is_file($value)) {
        dumpType($value);
    }
    if (is_dir($path) || is_link($path)) {
        dumpType($path);
    }
    if (is_readable($path)) {
        dumpType($path);
    } else {
        dumpType($path);
    }
}
