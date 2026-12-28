<?php

declare(strict_types=1);

namespace ListValueTypes;

final class Tree
{
    /** @var list<array> */
    public array $property = [];

    /** @return list<array> */
    public function listOfArrays(): array
    {
        return [];
    }

    /** @return non-empty-list<array> */
    public function nonEmptyListOfArrays(): array
    {
        return [[]];
    }

    /** @return list<iterable> */
    public function listOfIterables(): array
    {
        return [];
    }

    /** @return array<int, array> */
    public function arrayOfArrays(): array
    {
        return [];
    }

    /** @return non-empty-array<int, array> */
    public function nonEmptyArrayOfArrays(): array
    {
        return [[]];
    }

    /** @return list<list<array>> */
    public function listOfLists(): array
    {
        return [];
    }

    /** @return list<array<int, array>> */
    public function listOfArraysOfArrays(): array
    {
        return [];
    }

    /** @return list<array{a: array}> */
    public function listOfShapes(): array
    {
        return [];
    }

    /** @return list<array|int> */
    public function listOfUnions(): array
    {
        return [];
    }

    /** @return list<\Traversable<int, array>> */
    public function listOfTraversables(): array
    {
        return [];
    }

    /** @return iterable<list<array>> */
    public function iterableOfLists(): iterable
    {
        return [];
    }

    /** @return list */
    public function listWithoutValue(): array
    {
        return [];
    }

    /**
     * @param list<array> $silent
     * @param array<list> $reported
     */
    public function parameters(array $silent, array $reported): void
    {
    }
}
