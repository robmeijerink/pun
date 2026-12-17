<?php

declare(strict_types=1);

namespace ArgumentBasedArrays;

/**
 * @param array<int, array<string, mixed>> $rowsById
 * @param list<mixed> $used
 */
function countUnused(array $rowsById, array $used): int
{
    $ids = [];
    foreach ($rowsById as $row) {
        $ids[] = $row['id'];
    }

    $total = 0;
    foreach (array_diff($ids, $used) as $id) {
        $total += count($rowsById[$id]);
    }

    return $total;
}

/**
 * @param list<mixed> $mixed
 * @param list<int> $ints
 * @param non-empty-list<int> $nonEmpty
 * @param array<string, int> $byName
 */
function types(array $mixed, array $ints, array $nonEmpty, array $byName): void
{
    \PHPStan\dumpType(array_diff($mixed, $ints));
    \PHPStan\dumpType(array_diff($ints, $mixed));
    \PHPStan\dumpType(array_intersect($mixed, $ints));
    \PHPStan\dumpType(array_diff_assoc($mixed, $ints));
    \PHPStan\dumpType(array_diff_key($byName, $ints));
    \PHPStan\dumpType(array_unique($nonEmpty));
    \PHPStan\dumpType(array_unique($mixed));
    \PHPStan\dumpType(array_intersect($nonEmpty, $ints));
    \PHPStan\dumpType(array_diff([1, 2], [2]));
}
