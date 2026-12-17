<?php

declare(strict_types=1);

namespace FinallyThrowPoints;

function render(string $image, callable $run): string
{
    try {
        $run();
        if (! is_file($image)) {
            throw new \RuntimeException('Rendering failed.');
        }

        return (string) file_get_contents($image);
    } finally {
        if (is_file($image)) {
            unlink($image);
        }
    }
}

function probe(string $image, callable $run): void
{
    try {
        $run();
        if (! is_file($image)) {
            throw new \RuntimeException('Rendering failed.');
        }
    } finally {
        \PHPStan\dumpType(is_file($image));
    }
}

function narrowed(?int $value, callable $run): int
{
    try {
        $run();
        if ($value === null) {
            throw new \RuntimeException('Missing.');
        }

        return $value;
    } finally {
        \PHPStan\dumpType($value);
    }
}

function noThrowPoint(?int $value): int
{
    try {
        if ($value === null) {
            $value = 0;
        }

        return $value;
    } finally {
        \PHPStan\dumpType($value);
    }
}

function clauseOnly(mixed $a, mixed $b): void
{
    try {
        if (! is_string($a) && ! is_int($b)) {
            throw new \RuntimeException('Missing.');
        }
    } finally {
        if (is_string($a) || is_int($b)) {
            echo 'checked';
        }
    }
}

function rememberedBefore(string $image): void
{
    if (! is_file($image)) {
        return;
    }

    try {
        if (rand(0, 1) === 1) {
            throw new \RuntimeException('Rendering failed.');
        }
    } finally {
        \PHPStan\dumpType(is_file($image));
    }
}
