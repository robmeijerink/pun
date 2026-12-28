<?php declare(strict_types = 1);

namespace AnnotationMethods;

/**
 * @template T
 * @method bool compare(T $t)
 * @method void take(int $i)
 * @method void many(T ...$values)
 * @method void pair(array<int, T> $list, ?T $maybe = null)
 */
class Box
{
    /** @param array<mixed> $args */
    public function __call(string $name, array $args): bool
    {
        return true;
    }
}

/** @extends Box<string> */
final class StringBox extends Box {}

/**
 * @template K of int
 * @method void put(K $k)
 */
final class Bounded
{
    /** @param array<mixed> $args */
    public function __call(string $name, array $args): bool
    {
        return true;
    }
}

/**
 * @template K of int
 */
final class Declared
{
    /** @param K $k */
    public function put($k): void {}
}

/** @param Box<int> $box */
function typed(Box $box, StringBox $strings): void
{
    $box->take('a');
    $box->compare(true);
    $box->many(1, 'a');
    $box->pair(['a'], 'b');
    $strings->compare(1);

    $box->take(1);
    $box->compare(1);
    $box->many(1, 2);
    $box->pair([1], null);
    $strings->compare('ok');
}

function unbound(Box $box, Bounded $bounded, Declared $declared): void
{
    $box->compare(true);
    $bounded->put('x');
    $bounded->put(1);
    $declared->put('x');
    $declared->put(1);
}
