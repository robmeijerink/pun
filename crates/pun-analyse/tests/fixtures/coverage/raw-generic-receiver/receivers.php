<?php

namespace RawGenericReceiver;

/**
 * @template T of \Countable
 */
class Box
{
    /** @param callable(T): void $callback */
    public function each(callable $callback): void
    {
    }

    /** @param T $item */
    public function add(object $item): void
    {
    }

    /** @param \Closure(T): bool $filter */
    public function filter(\Closure $filter): void
    {
    }

    public function own(): void
    {
        $this->each(fn (\ArrayObject $item) => null);
    }
}

class CountableBox extends Box
{
}

/**
 * @template TKey of array-key
 * @template TValue
 */
class Pairs
{
    /** @param callable(TValue, TKey): void $callback */
    public function each(callable $callback): void
    {
    }
}

/**
 * @template T = \ArrayObject
 */
class Defaulted
{
    /** @param T $item */
    public function add(mixed $item): void
    {
    }
}

function raw(Box $box, CountableBox $subclass, Pairs $pairs, Defaulted $defaulted): void
{
    $box->each(fn (\ArrayObject $item) => null);
    $box->each(function (\ArrayObject $item): void {
    });
    $box->filter(fn (\ArrayObject $item): bool => true);
    $box->add(new \stdClass());
    $box->each(fn (\Countable $item) => null);
    $subclass->add(new \stdClass());
    $pairs->each(fn (string $value, int $key) => null);
    $defaulted->add(new \stdClass());
    $defaulted->add(new \ArrayObject());
}

/** @param Box<\Countable> $box */
function generic(Box $box): void
{
    $box->each(fn (\ArrayObject $item) => null);
}
