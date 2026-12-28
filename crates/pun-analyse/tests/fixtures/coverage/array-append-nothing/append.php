<?php

declare(strict_types=1);

namespace ArrayAppendNothing;

use function PHPStan\dumpType;

/** @param list<int> $list */
function push(array $list): void
{
    $empty = [];
    array_push($empty, ...[]);
    dumpType($empty);

    $integerKeys = [5 => 1];
    array_push($integerKeys, ...[]);
    dumpType($integerKeys);

    array_push($list, ...[], ...[]);
    dumpType($list);
}

function unshift(): int
{
    $stringKeys = ['k' => 1];
    array_unshift($stringKeys, ...[]);
    dumpType($stringKeys);

    $renumbered = [5 => 1];
    array_unshift($renumbered, ...[]);

    return $renumbered[0];
}
