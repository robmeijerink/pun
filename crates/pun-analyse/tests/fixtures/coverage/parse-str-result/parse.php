<?php

declare(strict_types=1);

namespace ParseStrResult;

/** @param array<string, mixed> $values */
function takesStringKeys(array $values): void
{
}

/** @param array<int|string, mixed> $values */
function takesAnyKeys(array $values): void
{
}

function parsed(string $query): void
{
    parse_str($query, $result);
    \PHPStan\dumpType($result);
    takesAnyKeys($result);
    takesStringKeys($result);
}

/** @param lowercase-string $query */
function parsedLowercase(string $query): void
{
    parse_str($query, $result);
    \PHPStan\dumpType($result);
}

/** @param uppercase-string $query */
function parsedUppercase(string $query): void
{
    parse_str($query, $result);
    \PHPStan\dumpType($result);
}

function parsedLiterals(): void
{
    parse_str('a=1&b=2', $lower);
    \PHPStan\dumpType($lower);
    parse_str('A=1', $upper);
    \PHPStan\dumpType($upper);
    parse_str('0=1', $digits);
    \PHPStan\dumpType($digits);
}

function parsedMultibyte(string $query): void
{
    if (mb_parse_str($query, $result)) {
        \PHPStan\dumpType($result);
    }
}

/** @param array<string, string> $result */
function parsedIntoTypedArray(string $query, array $result): void
{
    parse_str($query, $result);
    \PHPStan\dumpType($result);
}

function parsedNonString(int|string $query): void
{
    parse_str($query, $result);
    \PHPStan\dumpType($result);
}
