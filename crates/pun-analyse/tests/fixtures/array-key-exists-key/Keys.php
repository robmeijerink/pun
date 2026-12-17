<?php

declare(strict_types=1);

/**
 * @param array<int|string, mixed> $byCode
 * @param array<string, mixed> $row
 * @param array<int, string> $byId
 */
function find(array $byCode, array $row, array $byId, int|bool $flag): mixed
{
    if (array_key_exists($row['code'], $byCode)) {
        \PHPStan\dumpType($row['code']);
        return $byCode[$row['code']];
    }
    if (array_key_exists($flag, $byId)) {
        \PHPStan\dumpType($flag);
    }

    return null;
}
