<?php

declare(strict_types=1);

namespace ForeachExitNarrowing;

use InvalidArgumentException;

/** @param array<int|string, string> $query */
function send(array $query): void
{
}

function sendParsed(string $queryString): void
{
    parse_str($queryString, $query);
    foreach ($query as $value) {
        if (! is_string($value)) {
            throw new InvalidArgumentException('Nested query values are not supported.');
        }
    }
    send($query);
}

/** @param array<string, int|string> $values */
function sendValues(array $values): void
{
    foreach ($values as $value) {
        if (! is_string($value)) {
            return;
        }
    }
    \PHPStan\dumpType($values);
    send($values);
}

/** @param list<int|string> $values */
function exitsOnBadValue(array $values): void
{
    foreach ($values as $value) {
        if (is_int($value)) {
            exit(1);
        }
    }
    \PHPStan\dumpType($values);
}

/** @param array<string, int|string> $values */
function breaksOnBadValue(array $values): void
{
    foreach ($values as $value) {
        if (! is_string($value)) {
            break;
        }
    }
    \PHPStan\dumpType($values);
}

/** @param array<string, int|string> $values */
function continuesOnBadValue(array $values): void
{
    foreach ($values as $value) {
        if (! is_string($value)) {
            continue;
        }
    }
    \PHPStan\dumpType($values);
}

/** @param array<string, int|string> $values */
function byReference(array $values): void
{
    foreach ($values as &$value) {
        if (! is_string($value)) {
            return;
        }
    }
    unset($value);
    \PHPStan\dumpType($values);
}

/** @param array<string, int|string> $values */
function modifiedInLoop(array $values): void
{
    foreach ($values as $key => $value) {
        if (! is_string($value)) {
            return;
        }
        $values[$key] = 1;
    }
    \PHPStan\dumpType($values);
}

/** @param array<string, int|string> $values */
function checksSomeValues(array $values, bool $flag): void
{
    foreach ($values as $value) {
        if ($flag && ! is_string($value)) {
            return;
        }
    }
    \PHPStan\dumpType($values);
}

/** @param array<string, int|string> $values */
function valueReassigned(array $values): void
{
    foreach ($values as $value) {
        $value = 1;
        if (! is_int($value)) {
            return;
        }
    }
    \PHPStan\dumpType($values);
}

/** @param array<int|string, int> $values */
function narrowsKey(array $values): void
{
    foreach ($values as $key => $value) {
        if (! is_string($key)) {
            return;
        }
    }
    \PHPStan\dumpType($values);
}

final class Holder
{
    /** @var array<string, int|string> */
    public array $values = [];

    public function property(): void
    {
        foreach ($this->values as $value) {
            if (! is_string($value)) {
                return;
            }
        }
        \PHPStan\dumpType($this->values);
    }
}

/** @param array<string, int|string|null> $values */
function narrowsToNonNull(array $values): void
{
    foreach ($values as $value) {
        if ($value === null) {
            throw new InvalidArgumentException('null');
        }
    }
    \PHPStan\dumpType($values);
}

/** @param array<string, int|string> $values */
function withKey(array $values): void
{
    foreach ($values as $key => $value) {
        if (! is_string($value)) {
            return;
        }
    }
    \PHPStan\dumpType($values);
}

/** @param array<string, int|string> $values */
function checksOffset(array $values): void
{
    foreach ($values as $key => $value) {
        if (! is_string($values[$key])) {
            return;
        }
    }
    \PHPStan\dumpType($values);
}

/** @param array<string, int|string> $values */
function keyReassigned(array $values): void
{
    foreach ($values as $key => $value) {
        $key = 'other';
        if (! is_string($value)) {
            return;
        }
    }
    \PHPStan\dumpType($values);
}

/** @param array{a: int|string, b: int|string} $values */
function shape(array $values): void
{
    foreach ($values as $value) {
        if (! is_string($value)) {
            return;
        }
    }
    \PHPStan\dumpType($values);
}

/** @param iterable<string, int|string> $values */
function iterableValues(iterable $values): void
{
    foreach ($values as $value) {
        if (! is_string($value)) {
            return;
        }
    }
    \PHPStan\dumpType($values);
}
