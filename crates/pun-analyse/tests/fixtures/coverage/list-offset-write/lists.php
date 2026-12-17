<?php

declare(strict_types=1);

namespace ListOffsetWrite;

final class Item
{
    public function __construct(public int $value) {}
}

/**
 * @param list<Item> $items
 * @return list<Item>
 */
function trimFromEnd(array $items, int $excess): array
{
    for ($index = count($items) - 1; $index >= 0 && $excess > 0; $index--) {
        $taken = min($items[$index]->value, $excess);
        $excess -= $taken;
        $items[$index] = new Item($items[$index]->value - $taken);
    }

    return array_values($items);
}

/**
 * @param list<int> $items
 * @return array<int, int>
 */
function unknownOffset(array $items, int $index): array
{
    $items[$index] = 1;
    \PHPStan\dumpType($items);

    return $items;
}

/**
 * @param list<int> $items
 * @return array<int, int>
 */
function readOffset(array $items, int $index): array
{
    if (isset($items[$index])) {
        $items[$index] = 1;
    }
    \PHPStan\dumpType($items);

    return $items;
}

/**
 * @param list<int> $items
 * @return array<int, int>
 */
function nextOffset(array $items, int $index): array
{
    if (isset($items[$index])) {
        $items[$index + 1] = 1;
    }
    \PHPStan\dumpType($items);

    return $items;
}

/**
 * @param non-empty-list<int> $items
 * @return array<int, int>
 */
function lastOffset(array $items): array
{
    $items[array_key_last($items)] = 1;
    \PHPStan\dumpType($items);

    return $items;
}

/**
 * @param non-empty-list<int> $items
 * @return array<int, int>
 */
function countOffset(array $items): array
{
    $items[count($items) - 1] = 1;
    \PHPStan\dumpType($items);

    return $items;
}
