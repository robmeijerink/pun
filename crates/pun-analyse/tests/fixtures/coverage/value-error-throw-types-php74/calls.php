<?php

declare(strict_types=1);

namespace ValueErrorThrowTypes;

/**
 * @param list<int> $ints
 * @param mixed $value
 */
function f(array $ints, int $mode, $value): int
{
    try {
        $a = sprintf('%*d', $mode, 1);
    } catch (\ValueError $e) {
    }
    try {
        $a = max($ints);
    } catch (\ValueError $e) {
    }
    try {
        $a = round(1.5, 0, $mode);
    } catch (\ValueError $e) {
    }
    try {
        $a = array_chunk($ints, $mode);
    } catch (\ValueError $e) {
    }
    try {
        $a = get_class($value);
    } catch (\TypeError $e) {
    }

    return 1;
}
