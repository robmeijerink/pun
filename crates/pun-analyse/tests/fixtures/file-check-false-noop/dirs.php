<?php

declare(strict_types=1);

namespace FileCheckFalseNoop;

function ensureDirectory(string $directory): bool
{
    if (! is_dir($directory) && ! @mkdir($directory, 0700, true) && ! is_dir($directory)) {
        return false;
    }

    return true;
}

function missingFile(string $path): bool
{
    if (is_file($path)) {
        return true;
    }
    \PHPStan\dumpType(is_file($path));

    return file_exists($path) || is_file($path);
}

function existingDirectory(string $directory): bool
{
    if (! is_dir($directory)) {
        return false;
    }
    \PHPStan\dumpType(is_dir($directory));

    return is_dir($directory);
}

function exists(string $path): bool
{
    return true;
}

function userCheck(string $path): bool
{
    if (exists($path)) {
        return true;
    }
    \PHPStan\dumpType(exists($path));

    return false;
}
