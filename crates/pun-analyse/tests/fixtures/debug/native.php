<?php

namespace DebugNative;

use function PHPStan\dumpNativeType;

/** @param non-empty-array $b */
function narrowed(array $a, array $b): void
{
    if ($a === []) {
        return;
    }

    dumpNativeType($a);
    dumpNativeType($b);

    dumpNativeType($a, $b);
}

/**
 * @param positive-int $count
 * @return list<string>
 */
function documented(int $count, mixed $value): array
{
    /** @var array<string, int> $map */
    $map = [];
    dumpNativeType($count, $map);
    if (is_string($value)) {
        dumpNativeType($value);
    }
    $list = documented(1, null);
    dumpNativeType($list);

    return [];
}

$bool = (bool) random_int(0, 1);
$int = random_int(0, 100);
dumpNativeType($int, $bool);
