<?php

declare(strict_types=1);

namespace KeyTemplates;

use Closure;

/** @template T */
final class Box
{
    /** @param T $value */
    public function __construct(public mixed $value) {}

    /** @return T */
    public function get(): mixed
    {
        return $this->value;
    }
}

final class Registry
{
    /** @param array<K of string, Closure(Box<K>): mixed> $handlers */
    public function handle(array $handlers): void {}

    /** @param string|array<K of int|string, (Closure(Box<K>): mixed)|string|array<mixed>> $relations */
    public function load(string|array $relations): void {}

    /** @param array<string, Closure(Box<string>): mixed> $handlers */
    public function plain(array $handlers): void {}

    /** @param array<K of 'a'|'b', list<K>> $lists */
    public function lists(array $lists): void
    {
        \PHPStan\dumpType($lists);
        \PHPStan\dumpType($lists['a']);
        foreach ($lists as $key => $list) {
            \PHPStan\dumpType($key);
            \PHPStan\dumpType($list);
        }
    }

    /** @param non-empty-array<K of string, Box<K>> $boxes */
    public function boxes(array $boxes): void
    {
        \PHPStan\dumpType($boxes);
        \PHPStan\dumpType($boxes['x']);
        \PHPStan\dumpType(array_keys($boxes));
        \PHPStan\dumpType(array_values($boxes));
    }
}

function run(Registry $registry, string $key): void
{
    $registry->handle([
        'one' => function ($box) {
            \PHPStan\dumpType($box);
            \PHPStan\dumpType($box->get());
        },
        'two' => fn ($box) => \PHPStan\dumpType($box),
        $key => fn ($box) => \PHPStan\dumpType($box),
    ]);
    $registry->handle([5 => fn ($box) => \PHPStan\dumpType($box)]);
    $registry->load(['one' => fn ($box) => \PHPStan\dumpType($box), 'two', 'three' => ['x']]);
    $registry->load([fn ($box) => \PHPStan\dumpType($box)]);
    $registry->plain(['one' => fn ($box) => \PHPStan\dumpType($box)]);
    $registry->lists(['a' => ['a'], 'b' => ['b']]);
    $registry->lists(['a' => ['b']]);
    $registry->lists(['c' => ['c']]);
    $registry->boxes(['x' => new Box('x')]);
    $registry->boxes(['x' => new Box('y')]);
    $registry->boxes([]);
}

/**
 * @param array<int, K of string> $inValue
 * @param list<K of int> $inList
 * @param Box<K of int> $inGenericObject
 * @param iterable<K of int, K> $inIterable
 * @param array<K of int> $withoutValue
 * @param array<K of float, K> $boundNotArrayKey
 */
function invalid(array $inValue, array $inList, Box $inGenericObject, iterable $inIterable, array $withoutValue, array $boundNotArrayKey): void {}

/**
 * @template K of string
 * @param K $outer
 * @param array<K of 'a'|'b', list<K>> $own
 * @return K
 */
function sameName(string $outer, array $own): string
{
    return $outer;
}

/** @param array<K of string, array<K of int, Box<K>>> $nested */
function nested(array $nested): void
{
    \PHPStan\dumpType($nested['a'][1]);
}

/** @param array<string, list<int>> $plain */
function plainArray(array $plain): void
{
    \PHPStan\dumpType($plain['a']);
}

function outside(Registry $registry): void
{
    \PHPStan\dumpType(sameName('outer', ['a' => ['a']]));
    $registry->load('one');
    $registry->load(['one' => 1]);
}

/** @param array<K of \stdClass, K> $a */
function noArrayKey(array $a): void
{
    \PHPStan\dumpType($a);
}
