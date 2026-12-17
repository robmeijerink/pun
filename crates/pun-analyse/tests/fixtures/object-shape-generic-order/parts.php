<?php

declare(strict_types=1);

namespace ObjectShapeGenericOrder;

/**
 * @template TValue
 */
final class Box
{
    /** @param list<TValue> $items */
    public function __construct(public array $items = []) {}

    public function noop(): void {}
}

final class Parts
{
    /** @return Box<object{name: string, id: int}> */
    public static function nameFirst(): Box
    {
        return new Box();
    }

    /** @return Box<object{id: int, name: string}> */
    public static function idFirst(): Box
    {
        return new Box();
    }

    /** @return Box<object{id: int, name: string, extra: bool}> */
    public static function extra(): Box
    {
        return new Box();
    }

    /** @return Box<object{id: string, name: string}> */
    public static function otherTypes(): Box
    {
        return new Box();
    }

    /** @return Box<object{name: string, id?: int}> */
    public static function optional(): Box
    {
        return new Box();
    }

    /** @param Box<object{name: string, id: int}> $parts */
    public static function count(Box $parts): int
    {
        return count($parts->items);
    }

    /** @return list<int> */
    public static function other(): array
    {
        return [];
    }

    /** @return list<int> */
    public static function take(int $count): array
    {
        return array_fill(0, $count, 0);
    }
}

function otherOrder(): int
{
    return Parts::count(Parts::idFirst());
}

function extraProperty(): int
{
    return Parts::count(Parts::extra());
}

function otherPropertyTypes(): int
{
    return Parts::count(Parts::otherTypes());
}

function optionalProperty(): int
{
    return Parts::count(Parts::optional());
}

function sameOrderAfterCall(): int
{
    $parts = Parts::nameFirst();
    $others = Parts::other();
    \PHPStan\dumpType($parts);

    return count($others) + Parts::count($parts);
}

function sameOrderAfterCallWithArgument(): int
{
    $parts = Parts::nameFirst();
    $others = Parts::take(2);
    \PHPStan\dumpType($parts);

    return count($others) + Parts::count($parts);
}

function sameOrderAfterInstanceCall(Box $box): int
{
    $parts = Parts::nameFirst();
    $box->noop();
    \PHPStan\dumpType($parts);

    return Parts::count($parts);
}

function sameOrderNoCall(): int
{
    $parts = Parts::nameFirst();
    \PHPStan\dumpType($parts);

    return Parts::count($parts);
}
