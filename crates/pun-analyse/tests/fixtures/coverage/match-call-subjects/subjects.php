<?php

declare(strict_types=1);

namespace MatchCallSubjects;

use function PHPStan\dumpType;

final class A
{
}

final class B
{
}

/** @param array<string> $arr */
function issue(array $arr): void
{
    $r = match (count($arr)) {
        0 => dumpType($arr),
        1 => dumpType($arr),
        default => dumpType($arr),
    };

    if (count($arr) === 1) {
        dumpType($arr);
    }
}

/** @param array<string> $arr */
function calls(array $arr, A|B $x, int|string $g, string $s): void
{
    $r = match (count($arr)) {
        1, 2 => dumpType($arr),
        default => dumpType($arr),
    };
    $r = match (sizeof($arr)) {
        0 => dumpType($arr),
        default => dumpType($arr),
    };
    $r = match (get_class($x)) {
        A::class => dumpType($x),
        default => null,
    };
    $r = match ($x::class) {
        A::class => dumpType($x),
        default => null,
    };
    $r = match (gettype($g)) {
        'integer' => dumpType($g),
        default => dumpType($g),
    };
    $r = match (strlen($s)) {
        0 => dumpType($s),
        default => dumpType($s),
    };
}

/** @param list<int> $list */
function effects(array $list): void
{
    $r = match (array_pop($list)) {
        null => dumpType($list),
        default => dumpType($list),
    };
    dumpType($list);
    $r = match (count(array_filter($list))) {
        0 => dumpType($list),
        default => dumpType($list),
    };
    $i = 0;
    $r = match (++$i) {
        1 => dumpType($i),
        default => dumpType($i),
    };
    echo match (rand(0, 2)) {
        0 => 'a',
        1 => 'b',
        2 => 'c',
    };
}

function increment(int $n): void
{
    echo 0;
    $r = match (++$n) {
        1 => dumpType($n),
        default => dumpType($n),
    };
    dumpType($n);
}

function non(): void
{
}

function single(string $value): void
{
    echo $value;
}

/** @param non-empty-array<string> $values */
function multiple(array $values): void
{
    echo count($values);
}

/** @param array<string> $arr */
function bug10974(array $arr): void
{
    match (count($arr)) {
        0 => non(),
        1 => single(reset($arr)),
        default => multiple($arr),
    };
}
