<?php

declare(strict_types=1);

/**
 * @param list<array{owner: int, date: string, previous: string}> $rows
 * @return array<string, array<int, int>>
 */
function runs(array $rows): array
{
    $runs = $previous = $starts = [];
    foreach ($rows as $row) {
        $owner = $row['owner'];
        if (($previous[$owner] ?? null) === $row['previous']) {
            ++$runs[$starts[$owner]][$owner];
        } else {
            $starts[$owner] = $row['date'];
            $runs[$row['date']][$owner] = 1;
        }
        $previous[$owner] = $row['date'];
    }

    return $runs;
}
