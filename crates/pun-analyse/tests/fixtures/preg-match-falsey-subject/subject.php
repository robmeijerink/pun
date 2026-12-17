<?php

declare(strict_types=1);

namespace PregMatchFalseySubject;

function single(string $value): string
{
    if (preg_match('/[\x00-\x20]/', $value)) {
        \PHPStan\dumpType($value);

        return '';
    }
    \PHPStan\dumpType($value);

    return $value;
}

function orEmpty(string $value): ?string
{
    if ($value === '' || preg_match('/x/', $value)) {
        \PHPStan\dumpType($value);

        return null;
    }
    \PHPStan\dumpType($value);

    return $value;
}

function orEmptyCompared(string $value): ?string
{
    if ($value === '' || preg_match('/x/', $value) === 1) {
        return null;
    }
    \PHPStan\dumpType($value);

    return $value;
}

function emptyLast(string $value): ?string
{
    if (preg_match('/x/', $value) || $value === '') {
        return null;
    }
    \PHPStan\dumpType($value);

    return $value;
}

function negated(string $value): ?string
{
    if (!preg_match('/(\d+)/', $value, $matches)) {
        \PHPStan\dumpType($value);
        \PHPStan\dumpType($matches);

        return null;
    }
    \PHPStan\dumpType($value);
    \PHPStan\dumpType($matches);

    return $matches[1];
}

function bothNonEmpty(string $value): ?string
{
    if ($value !== '' && preg_match('/x/', $value)) {
        \PHPStan\dumpType($value);

        return $value;
    }
    \PHPStan\dumpType($value);

    return null;
}
