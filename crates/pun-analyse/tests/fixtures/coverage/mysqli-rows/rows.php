<?php

declare(strict_types=1);

namespace MysqliRows;

use mysqli_result;

use function PHPStan\dumpType;

/** @return array<string, mixed>|null */
function firstRow(mysqli_result $result): ?array
{
    $row = $result->fetch_assoc();
    dumpType($row);

    return is_array($row) ? $row : null;
}

/** @return list<array<string, mixed>> */
function allRows(mysqli_result $result): array
{
    dumpType($result->fetch_all(MYSQLI_ASSOC));

    return $result->fetch_all(MYSQLI_ASSOC);
}

/** @return array<string, mixed>|null */
function firstRowOf(mysqli_result $result): ?array
{
    $row = mysqli_fetch_assoc($result);
    dumpType($row);
    dumpType(mysqli_fetch_all($result));

    return is_array($row) ? $row : null;
}

/** @return array<int, mixed>|null */
function numbered(mysqli_result $result): ?array
{
    // the rows are keyed by column name, so they are no arrays with int keys
    $row = $result->fetch_assoc();

    return is_array($row) ? $row : null;
}
