<?php

namespace ForeachIterationConditions;

use function PHPStan\dumpType;

function direct(array $items)
{
    $depth = 0;

    foreach ($items as $item) {
        if ($item === '(') {
            $depth++;
        }

        if ($item === ')') {
            dumpType($depth);
        }
    }
}

function copied(array $items)
{
    $depth = 0;

    foreach ($items as $value) {
        $item = $value;

        if ($item === '(') {
            $depth++;
        }

        if ($item === ')') {
            dumpType($depth);
        }
    }
}

function keyGuard(array $items)
{
    $depth = 0;

    foreach ($items as $key => $item) {
        if ($key === 0) {
            $depth++;
        }

        if ($key === 1) {
            dumpType($depth);
        }
    }
}

function guardBefore(array $items)
{
    $depth = 0;

    foreach ($items as $item) {
        if ($item === ')') {
            dumpType($depth);
        }

        if ($item === '(') {
            $depth++;
        }
    }
}

function boolFlag(array $items)
{
    $open = false;

    foreach ($items as $item) {
        if ($item === '(') {
            $open = true;
        }

        if ($item === ')' && $open) {
            echo 'closed';
        }
    }
}

function assigned(array $items)
{
    $last = null;

    foreach ($items as $item) {
        if ($item === 'a') {
            $last = 'seen';
        }

        if ($item === 'b') {
            dumpType($last);
        }
    }
}

/** @param list<int> $items */
function typedCount(array $items)
{
    $count = 0;

    foreach ($items as $item) {
        if ($item === 1) {
            $count++;
        }

        if ($item === 2) {
            dumpType($count);
        }
    }
}

function split(array $pieces): array
{
    $parts = [''];
    $depth = 0;

    foreach ($pieces as $piece) {
        if ($depth === 0 && $piece === ',') {
            $parts[] = '';

            continue;
        }

        if ($piece === '(') {
            $depth++;
        }

        if ($piece === ')' && $depth > 0) {
            $depth--;
        }
    }

    return $parts;
}

/** @param array{a: 1, b: 2} $map */
function constantPairs(array $map)
{
    foreach ($map as $key => $value) {
        if ($key === 'a') {
            dumpType($value);
        }
    }
}

function nested(array $rows)
{
    foreach ($rows as $row) {
        $depth = 0;

        foreach ($row as $cell) {
            if ($cell === '(') {
                $depth++;
            }

            if ($cell === ')') {
                dumpType($depth);
            }
        }
    }
}

/** @param list<string> $items */
function whileLoop(array $items)
{
    $depth = 0;

    while (($item = array_shift($items)) !== null) {
        if ($item === '(') {
            $depth++;
        }

        if ($item === ')') {
            dumpType($depth);
        }
    }
}

function unchangedGuard(array $items, mixed $mode)
{
    $depth = 0;

    foreach ($items as $item) {
        if ($mode === '(') {
            $depth++;
        }

        if ($mode === ')') {
            dumpType($depth);
        }
    }
}

function whileUnchangedGuard(int $n, mixed $mode)
{
    $depth = 0;

    while ($n-- > 0) {
        if ($mode === '(') {
            $depth++;
        }

        if ($mode === ')') {
            dumpType($depth);
        }
    }
}
