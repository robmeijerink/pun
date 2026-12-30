<?php

declare(strict_types=1);

namespace StrictComparisonCasing;

/**
 * @param lowercase-string $lower
 * @param uppercase-string $upper
 * @param non-empty-string $nonEmpty
 * @param 'AB'|'CD' $constants
 */
function compare(string $lower, string $upper, string $nonEmpty, string $constants): void
{
    if ($lower === 'AB') {
        echo 1;
    }
    if ('AB' === $lower) {
        echo 2;
    }
    if ($lower !== 'AB') {
        echo 3;
    }
    if ($upper === 'ab') {
        echo 4;
    }
    if ($nonEmpty === '') {
        echo 5;
    }
    if ($lower === $constants) {
        echo 6;
    }
    if ($lower === 'ab') {
        echo 7;
    }
}
