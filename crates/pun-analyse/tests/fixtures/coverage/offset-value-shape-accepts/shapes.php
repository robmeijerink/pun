<?php

declare(strict_types=1);

/**
 * @param array<string, mixed> $value
 * @return array{name: string, age: int}
 */
function bothKeys(array $value): array
{
    if (! is_string($value['name'] ?? null) || ! is_int($value['age'] ?? null)) {
        throw new InvalidArgumentException('Invalid input.');
    }

    return $value;
}

/**
 * @param array<string, mixed> $value
 * @return array{name: string, nickname?: string}
 */
function optionalKeyUnknown(array $value): array
{
    if (! is_string($value['name'] ?? null)) {
        throw new InvalidArgumentException('Invalid input.');
    }

    return $value;
}

/**
 * @param array<string, mixed> $value
 * @return array{name: string, nickname?: string}
 */
function optionalKeyKnown(array $value): array
{
    if (! is_string($value['name'] ?? null) || ! is_string($value['nickname'] ?? null)) {
        throw new InvalidArgumentException('Invalid input.');
    }

    return $value;
}

/**
 * @param array<string, mixed> $value
 * @return array{name: string, nickname?: int}
 */
function optionalKeyWrongValue(array $value): array
{
    if (! is_string($value['name'] ?? null) || ! is_string($value['nickname'] ?? null)) {
        throw new InvalidArgumentException('Invalid input.');
    }

    return $value;
}

/**
 * @param array<string, mixed> $value
 * @return array{name: string, age: int}
 */
function missingKey(array $value): array
{
    if (! is_string($value['name'] ?? null)) {
        throw new InvalidArgumentException('Invalid input.');
    }

    return $value;
}

/**
 * @param array<string, mixed> $value
 * @return array{name: string, age: int}
 */
function wrongValue(array $value): array
{
    if (! is_string($value['name'] ?? null) || ! is_string($value['age'] ?? null)) {
        throw new InvalidArgumentException('Invalid input.');
    }

    return $value;
}

/**
 * @param array<string, int|string> $value
 * @return array{name: int}
 */
function typedValues(array $value): array
{
    if (! is_int($value['name'] ?? null)) {
        throw new InvalidArgumentException('Invalid input.');
    }

    return $value;
}

/**
 * @param array<string, int|string> $value
 * @return array{name: string, age: int}
 */
function typedValuesMissingKey(array $value): array
{
    if (! is_string($value['name'] ?? null)) {
        throw new InvalidArgumentException('Invalid input.');
    }

    return $value;
}

/** @param list<array{int, int}> $pairs */
function takesTuples(array $pairs): void
{
}

/** @param list<array<int, mixed>> $raw */
function tuples(array $raw): void
{
    $valid = [];
    foreach ($raw as $entry) {
        if (! is_int($entry[0] ?? null) || ! is_int($entry[1] ?? null)) {
            throw new InvalidArgumentException('Invalid entry.');
        }
        $valid[] = $entry;
    }
    \PHPStan\dumpType($valid);
    takesTuples($valid);
}

/** @param list<array<int, mixed>> $raw */
function strings(array $raw): void
{
    $valid = [];
    foreach ($raw as $entry) {
        if (! is_string($entry[0] ?? null) || ! is_int($entry[1] ?? null)) {
            throw new InvalidArgumentException('Invalid entry.');
        }
        $valid[] = $entry;
    }
    takesTuples($valid);
}
