<?php

declare(strict_types=1);

namespace EmptyArrayIdentity;

/**
 * @param array<string, mixed> $defaults
 * @param list<int> $fallback
 * @return array<mixed>
 */
function ids(array $defaults, array $fallback): array
{
    $ids = $defaults['ids'] ?? [];

    if ($ids === []) {
        \PHPStan\dumpType($ids);

        foreach ($fallback as $id) {
            $ids[] = $id;
        }
    }

    return is_array($ids) ? $ids : [];
}

function mixedFalse(mixed $value): mixed
{
    if ($value === []) {
        return null;
    }
    \PHPStan\dumpType($value);

    return $value;
}

function mixedNotIdentical(mixed $value): mixed
{
    if ($value !== []) {
        \PHPStan\dumpType($value);

        return $value;
    }
    \PHPStan\dumpType($value);

    return $value;
}

/**
 * @param list<int> $list
 * @return list<int>
 */
function typedList(array $list): array
{
    if ($list === []) {
        \PHPStan\dumpType($list);

        return $list;
    }
    \PHPStan\dumpType($list);

    return $list;
}

/**
 * @param array<string, int>|\Countable $value
 * @return array<string, int>|\Countable
 */
function countable(array|\Countable $value): array|\Countable
{
    if ($value === []) {
        \PHPStan\dumpType($value);
    } else {
        \PHPStan\dumpType($value);
    }
    if (count($value) === 0) {
        \PHPStan\dumpType($value);
    }

    return $value;
}

/**
 * @param array<string, int>|null $value
 * @return array<string, int>|null
 */
function nullable(?array $value): ?array
{
    if ($value === []) {
        \PHPStan\dumpType($value);
    } else {
        \PHPStan\dumpType($value);
    }

    return $value;
}
