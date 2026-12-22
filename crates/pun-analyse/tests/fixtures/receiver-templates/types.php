<?php

namespace ReceiverTemplates;

use function PHPStan\dumpType;

/**
 * @template TKey of array-key
 * @template TModel of Model
 */
class Items
{
}

/** @template TItems of Items */
trait HasItems
{
    /** @return TItems */
    public function items()
    {
        throw new \Exception;
    }

    /** @return class-string<TItems>|null */
    public function name()
    {
        return null;
    }
}

class Model
{
    /** @use HasItems<Items<array-key, static & self>> */
    use HasItems;
}

class Post extends Model
{
}

/** @template TModel of Model */
class Query
{
    /** @param TModel $model */
    public function __construct(private $model, private Post $post, private Model $any)
    {
    }

    /** @return Items<array-key, TModel> */
    public function get()
    {
        dumpType($this->model->name());
        dumpType($this->post->items());
        dumpType($this->any->items());

        return $this->model->items();
    }
}

/** @template T */
class Box
{
    /** @return T */
    public function value()
    {
        throw new \Exception;
    }

    /** @param Box<$this> $other */
    public function check(Box $other): static
    {
        return $other->value();
    }
}

/** @template TModel of Model */
class Factory
{
    /** @var array<class-string, callable(self): class-string<TModel>> */
    public static array $resolvers = [];

    /** @var TModel|null */
    public static $last;

    /** @return class-string<TModel>|null */
    public function modelName()
    {
        dumpType(static::$last);
        $resolver = static::$resolvers[static::class] ?? null;

        return $resolver === null ? null : $resolver($this);
    }
}

function outside(): void
{
    dumpType(Factory::$last);
}

/** @param string[] $names */
function search(mixed $needle, string $name, array $names): void
{
    if (in_array($needle, $names)) {
        dumpType(array_search($needle, $names));
    }
    if (in_array($name, $names, true)) {
        dumpType(array_search($name, $names, true));
    }
}

function merge(mixed $batch): void
{
    if (is_array($batch)) {
        dumpType(array_merge([], $batch));
        dumpType(array_merge($batch, []));
        $keys = [];
        $keys = array_merge($keys, $batch);
        dumpType(array_values($keys));
    }
}

function segments(string $name): void
{
    $segments = preg_split('/_/', $name);
    if (count($segments) > 0) {
        echo 'some';
    }
    if (count($segments) === 0) {
        echo 'none';
    }
}

/** @param array{names?: list<string>} $data */
function push(array $data, string $name): void
{
    array_push($data['names'], $name);
    dumpType($data);
}

abstract class Clock
{
    /** @return static|null */
    public static function make(): ?static
    {
        return null;
    }

    /** @param Box<static> $box */
    public function same(Box $box): void
    {
        dumpType(static::make());
        dumpType($box->value());
    }
}

/**
 * @param array<mixed> $levels
 * @param array<string> $items
 */
function keys(array $levels, array $items, int $mask): void
{
    foreach ($levels as $level => $value) {
        dumpType($level + 1);
        dumpType(~$level);
        dumpType($mask & ~$level);
    }
    end($items);
    takes_int(key($items) + 1);
}

function takes_int(int $value): void
{
}
