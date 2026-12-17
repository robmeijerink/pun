<?php

declare(strict_types=1);

namespace NestedGenericAliases;

/**
 * @template TValue
 */
final class Box
{
    /** @param list<TValue> $items */
    public function __construct(public array $items) {}
}

/**
 * @template T of SelfBox = SelfBox
 */
final class SelfBox
{
}

/**
 * @phpstan-type Row array{id: int, name: string}
 * @phpstan-type Other array{id: string}
 */
final class Rows
{
    /** @return Box<Box<Row>> */
    public function grouped(): Box
    {
        return new Box([new Box([['id' => 1, 'name' => 'a']])]);
    }

    /** @return Box<Box<Box<Row>>> */
    public function deeper(): Box
    {
        return new Box([]);
    }

    /** @param Box<Box<Row>> $grouped */
    public function count(Box $grouped): int
    {
        return count($grouped->items);
    }

    /** @param Box<Box<Other>> $grouped */
    public function countOther(Box $grouped): int
    {
        return count($grouped->items);
    }

    /** @param Box<SelfBox> $box */
    public function selfDefault(Box $box): void
    {
        \PHPStan\dumpType($box);
    }

    public function run(): int
    {
        \PHPStan\dumpType($this->grouped());
        \PHPStan\dumpType($this->deeper());

        return $this->count($this->grouped()) + $this->countOther($this->grouped());
    }
}
