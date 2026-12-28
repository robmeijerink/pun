<?php

declare(strict_types=1);

namespace ArrayCallbackParameters;

function f(): void
{
    $a = array_udiff([1, 2, 3], [4, 5, 6], function ($a, $b): int {
        \PHPStan\dumpType($a);
        return 0;
    });
    $b = array_udiff([1, 2, 3], [4, 5, 6], function (int $a, int $b): string {
        return $a . $b;
    });
    $c = array_diff_ukey([1, 2], [3], function ($a, $b): int {
        \PHPStan\dumpType($a);
        return 0;
    });
    $d = array_uintersect([1, 2], [3], function ($a, $b): int {
        \PHPStan\dumpType($a);
        return 0;
    });
    $e = array_udiff_uassoc(['a' => 1], ['b' => 2], function ($a, $b): int {
        \PHPStan\dumpType($a);
        return 0;
    }, function ($a, $b): int {
        \PHPStan\dumpType($a);
        return 0;
    });
}
