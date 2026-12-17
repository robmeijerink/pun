<?php

declare(strict_types=1);

namespace CompoundAssignKnownOffset;

/** @return array{open: int, done?: int} */
function add(bool $isDone, int $amount): array
{
    $counts = ['open' => 0];
    $field = $isDone ? 'done' : 'open';
    $counts[$field] ??= 0;
    $counts[$field] += $amount;

    return $counts;
}

/** @return array{open: int, done?: int} */
function assigned(bool $isDone, int $amount): array
{
    $counts = ['open' => 0];
    $field = $isDone ? 'done' : 'open';
    $counts[$field] = 0;
    $counts[$field] -= $amount;

    return $counts;
}

/** @param array<int, array<string, array{open: int, done?: int}>> $totals */
function nested(array $totals, int $owner, string $key, bool $isDone): int
{
    $field = $isDone ? 'done' : 'open';
    $totals[$owner][$key][$field] ??= 0;
    $totals[$owner][$key][$field] *= 2;

    return $totals[$owner][$key][$field];
}

/** @return array{open: int, done?: int} */
function unknown(bool $isDone, int $amount): array
{
    $counts = ['open' => 0];
    $field = $isDone ? 'done' : 'open';
    $counts[$field] += $amount;

    return $counts;
}
