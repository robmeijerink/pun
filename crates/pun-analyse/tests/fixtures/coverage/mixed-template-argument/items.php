<?php

declare(strict_types=1);

namespace MixedTemplateArgument;

use function PHPStan\dumpType;

class Model
{
    public bool $exists = true;
}

class User extends Model {}

/** @template T of Model */
class Items
{
    /** @param list<T> $items */
    public function __construct(public array $items) {}

    /** @return T|null */
    public function first()
    {
        return $this->items[0] ?? null;
    }

    /** @return list<T> */
    public function all(): array
    {
        return $this->items;
    }

    /** @param callable(T): void $callback */
    public function each(callable $callback): void {}

    /**
     * @template TResult
     * @param callable(T): TResult $callback
     * @return list<TResult>
     */
    public function map(callable $callback): array
    {
        return array_map($callback, $this->items);
    }
}

/**
 * @template T of Model
 * @extends Items<T>
 */
class SortedItems extends Items
{
    public function inherited(): void
    {
        dumpType($this->map(fn ($item) => $item));
        dumpType($this->map(fn ($item) => $item->exists));
    }
}

/** @param SortedItems<User> $items */
function userArgumentOfSubclass(SortedItems $items): void
{
    dumpType($items->map(fn ($item) => $item));
}

/** @param Items<mixed> $items */
function mixedArgument(Items $items): void
{
    dumpType($items->first());
    dumpType($items->all());
    dumpType($items->items);
    $items->each(function ($item): void {
        dumpType($item);
    });
    $items->each(function (mixed $item): void {
        dumpType($item);
    });
}

/** @param SortedItems<mixed> $items */
function mixedArgumentOfSubclass(SortedItems $items): void
{
    dumpType($items->first());
    dumpType($items->all());
    dumpType($items->map(fn ($item) => $item));
}

/** @param Items<Model> $items */
function modelArgument(Items $items): void
{
    dumpType($items->first());
}

function noArgument(Items $items): void
{
    dumpType($items->first());
    dumpType($items->all());
    $items->each(function ($item): void {
        dumpType($item);
    });
}

/**
 * @template T of Model
 * @param T $value
 * @return T
 */
function same($value)
{
    return $value;
}

function inferredFromMixed(mixed $value): void
{
    dumpType(same($value));
}
