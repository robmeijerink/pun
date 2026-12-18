<?php

declare(strict_types=1);

/**
 * @param list<array{owner: int, date: string}> $rows
 * @return array<int, string>
 */
function dumps(array $rows): array
{
    $starts = [];
    foreach ($rows as $row) {
        $owner = $row['owner'];
        if (isset($starts[$owner])) {
            \PHPStan\dumpType($starts);
            \PHPStan\dumpType($starts[$owner]);
        } else {
            $starts[$owner] = $row['date'];
        }
    }

    return $starts;
}

/**
 * @param list<int> $owners
 * @return array<int, string>
 */
function viaWhile(array $owners): array
{
    $starts = [];
    $i = 0;
    while ($i < count($owners)) {
        $owner = $owners[$i];
        if (rand(0, 1) === 1) {
            \PHPStan\dumpType($starts[$owner]);
        } else {
            $starts[$owner] = 'start';
        }
        $i++;
    }

    return $starts;
}

/**
 * @param list<int> $owners
 * @return array<int, string>
 */
function viaFor(array $owners): array
{
    $starts = [];
    for ($i = 0; $i < count($owners); $i++) {
        $owner = $owners[$i];
        if (rand(0, 1) === 1) {
            echo strlen($starts[$owner]);
        } else {
            $starts[$owner] = 'start';
        }
    }

    return $starts;
}

/**
 * @param list<int> $owners
 */
function stillReported(array $owners): int
{
    $totals = [];
    $sum = 0;
    foreach ($owners as $owner) {
        if (rand(0, 1) === 1) {
            $sum += $totals[$owner] * 2;
        } else {
            $totals[$owner] = 'none';
        }
    }

    return $sum;
}

/**
 * @param list<int> $values
 */
function definedLater(array $values): int
{
    $sum = 0;
    foreach ($values as $i => $value) {
        if ($i > 0) {
            \PHPStan\dumpType($previous);
        }
        $sum += $value;
        $previous = $value;
    }

    return $sum;
}

function doWhile(mixed $value): int
{
    $count = 0;
    do {
        \PHPStan\dumpType($value);
        $count++;
        $value = rand(0, 1) === 1 ? 'again' : null;
    } while (is_string($value));

    return $count;
}
