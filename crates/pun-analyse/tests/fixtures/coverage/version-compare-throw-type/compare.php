<?php

declare(strict_types=1);

namespace VersionCompareThrowType;

function f(string $operator): int
{
    try {
        $a = version_compare('1.0', '2.0');
    } catch (\ValueError $e) {
    }
    try {
        $a = version_compare('1.0', '2.0', '>=');
    } catch (\ValueError $e) {
    }
    try {
        $a = version_compare('1.0', '2.0', 'nope');
    } catch (\ValueError $e) {
    }
    try {
        $a = version_compare('1.0', '2.0', $operator);
    } catch (\ValueError $e) {
    }

    return 1;
}
