<?php

declare(strict_types=1);

namespace ForeachEntryOffsetWrite;

/**
 * @param list<array{group: string|null}> $rows
 * @return list<array{group: string|null, order: array{int}}>
 */
function ordered(array $rows): array
{
    foreach ($rows as $index => $row) {
        $rows[$index]['order'] = [$index];
    }

    usort($rows, fn (array $a, array $b): int => $a['order'] <=> $b['order']);

    return $rows;
}

/** @param array<string, array{group: string|null}> $rows */
function keyed(array $rows): int
{
    foreach ($rows as $key => $row) {
        $rows[$key]['order'] = 1;
    }
    \PHPStan\dumpType($rows);

    return count($rows);
}

/** @param list<array{group: string|null, tags: list<int>}> $rows */
function appendBelowEntry(array $rows): int
{
    foreach ($rows as $index => $row) {
        $rows[$index]['tags'][] = 'x';
    }
    \PHPStan\dumpType($rows);

    return count($rows);
}

/** @param list<array{group: string|null}> $rows */
function wholeEntry(array $rows): int
{
    foreach ($rows as $index => $row) {
        $rows[$index] = ['group' => 'x', 'order' => [$index]];
    }
    \PHPStan\dumpType($rows);

    return count($rows);
}

/** @param list<array{group: string|null}> $rows */
function appendToIterated(array $rows): int
{
    foreach ($rows as $index => $row) {
        $rows[$index]['order'] = [$index];
        $rows[] = ['group' => null];
    }
    \PHPStan\dumpType($rows);

    return count($rows);
}
