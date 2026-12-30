<?php

namespace InheritedAndRawTemplates;

/**
 * @template TKey of array-key
 * @template TValue
 */
interface Arrayable
{
}

/**
 * @template TKey of array-key
 * @template TValue
 * @implements Arrayable<TKey, TValue>
 */
class Items implements Arrayable
{
    /** @param Arrayable<TKey, TValue>|iterable<TKey, TValue>|null $items */
    final public function __construct($items = null)
    {
    }

    /**
     * @template TMap
     * @param callable(TValue, TKey): TMap $callback
     * @return static<TKey, TMap>
     */
    public function map(callable $callback)
    {
        return new static(array_map($callback, []));
    }

    /** `static` keeps the class's templates, and a mixed key takes its bound. */
    public function copy(mixed $value): void
    {
        text(new static($this));
        text(new static((array) $value));
    }

    /**
     * @template TNew of array-key
     * @param callable(TValue): TNew $by
     * @return static<TNew, TValue>
     */
    public function keyBy(callable $by)
    {
        return new static(array_map($by, []));
    }

    /**
     * @template TNew of array-key
     * @param callable(TValue): TNew $by
     * @return static<TNew, TValue>
     */
    public function groupBy(callable $by)
    {
        return new static(array_map($by, []));
    }
}

/**
 * @template TKey of array-key
 * @template TValue
 * @extends Items<TKey, TValue>
 */
class Models extends Items
{
    /** {@inheritDoc} */
    public function keyBy(callable $by)
    {
        return parent::keyBy($by);
    }

    /**
     * @template TNew of array-key
     * @param callable(TValue): TNew $by
     * @return static<TNew, TValue>
     */
    public function groupBy(callable $by)
    {
        return parent::groupBy($by);
    }
}

function text(string $value): void
{
}

/** An object that `instanceof` leaves without type arguments has its templates at their bounds. */
function raw(mixed $value): void
{
    if ($value instanceof Items || is_array($value)) {
        text(new Items($value));
        text((new Items($value))->map(fn ($item) => 1));
    }
    if ($value instanceof Items) {
        text(new Items($value));
    }
}

/**
 * An inherited `@template` is no template of the call, so nothing asks to resolve it.
 *
 * @param Models<int, string> $models
 */
function inherited(Models $models, callable $by): void
{
    $models->keyBy($by);
    $models->groupBy($by);
}
