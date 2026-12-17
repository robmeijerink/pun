<?php

declare(strict_types=1);

namespace App;

final class Order
{
    public string $id = '';
}

final class Item {}

final class Orders
{
    /** @return \Generator|Order[] */
    public function each(): \Generator
    {
        yield new Order;
    }
}

final class Report
{
    /** @return list<string> */
    public function ids(Orders $orders): array
    {
        $ids = [];

        foreach ($orders->each() as $order) {
            $ids[] = $order->id;
        }

        return $ids;
    }
}

/**
 * @param \Generator|Order[] $generator
 * @param Order|Item[] $plain
 * @param \Generator<int, Item>|Order[] $generic
 * @param array|Order[] $array
 * @param iterable|Order[] $iterable
 * @param \Traversable|Order[] $traversable
 * @param \Generator|Order[]|Item[] $two
 * @param \Generator|int[] $ints
 * @param \Generator<int, Item> $items
 */
function types($generator, $plain, $generic, $array, $iterable, $traversable, $two, $ints, $items, bool $keep): void
{
    \PHPStan\dumpType($generator);
    \PHPStan\dumpType($plain);
    \PHPStan\dumpType($generic);
    \PHPStan\dumpType($array);
    \PHPStan\dumpType($iterable);
    \PHPStan\dumpType($traversable);
    \PHPStan\dumpType($two);
    \PHPStan\dumpType($ints);
    \PHPStan\dumpType(iterator_to_array($generator, false));
    \PHPStan\dumpType(iterator_to_array($generator));
    \PHPStan\dumpType(iterator_to_array($traversable, false));
    \PHPStan\dumpType(iterator_to_array($items));
    \PHPStan\dumpType(iterator_to_array($items, $keep));
}
