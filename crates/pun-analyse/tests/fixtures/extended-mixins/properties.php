<?php

namespace MixinProperties;

/** @property int $total */
final class Source
{
    public string $name = '';

    public function __get(string $name): mixed
    {
        return 1;
    }
}

/** @mixin Source */
final class WithoutGet
{
    public function read(): void
    {
        echo $this->total;
        echo $this->name;
    }
}

/** @mixin Source */
class Open {}

final class ChildOfOpen extends Open {}

/** @mixin Source */
final readonly class Immutable {}

/** @mixin Source */
enum Suit
{
    case Hearts;
}

/** @mixin Source */
final class WithGet
{
    public function __get(string $name): mixed
    {
        return 1;
    }

    public function read(): string
    {
        return $this->total;
    }
}

/** @mixin Source */
final class WithSet
{
    public function __set(string $name, mixed $value): void {}
}

/** @mixin Source */
final class WithIsset
{
    public function __isset(string $name): bool
    {
        return true;
    }
}

/** @mixin Source */
#[\AllowDynamicProperties]
class Dynamic {}

final class ChildOfDynamic extends Dynamic {}

/** @mixin Source */
final class Standard extends \stdClass {}

/** @mixin WithoutGet */
final class Nested
{
    public function __get(string $name): mixed
    {
        return 1;
    }
}

class Declares
{
    public int $total = 1;
}

/** @phpstan-require-extends Declares */
interface RequiresDeclared {}

/**
 * @phpstan-require-extends WithGetBase
 * @mixin Source
 */
interface RequiresMagic {}

class WithGetBase
{
    public function __get(string $name): mixed
    {
        return 1;
    }
}

/**
 * @template T of object
 * @mixin T
 */
final class Box {}

/**
 * @template T of object
 * @mixin T
 */
final class MagicBox
{
    public function __get(string $name): mixed
    {
        return 1;
    }
}

function takes_string(string $s): void {}

function without_dynamic_properties(WithoutGet $a, Open $b, ChildOfOpen $c, Immutable $d, ?WithoutGet $e, Nested $f): void
{
    takes_string($a->total);
    takes_string($b->total);
    takes_string($c->total);
    takes_string($d->total);
    takes_string(Suit::Hearts->total);
    takes_string($e?->total);
    takes_string($f->total);
    takes_string($a->{'total'});
    $a->name->foo();
    \PHPStan\dumpType($a->total);
}

function with_dynamic_properties(WithGet $a, WithSet $b, WithIsset $c, Dynamic $d, ChildOfDynamic $e, RequiresMagic $f): void
{
    takes_string($a->total);
    takes_string($b->total);
    takes_string($c->total);
    takes_string($d->total);
    takes_string($e->total);
    takes_string($f->total);
    takes_string($a->{'total'});
    $a->name->foo();
    echo $a->missing;
}

function required(RequiresDeclared $a, Standard $b): void
{
    takes_string($a->total);
    echo $b->total;
}

/**
 * @param Box<Source> $box
 * @param MagicBox<Source> $magic
 */
function generic(Box $box, MagicBox $magic): void
{
    takes_string($box->total);
    takes_string($magic->total);
}

function guarded(WithoutGet $a, Open $b, WithGet $c): void
{
    echo isset($a->total) ? 1 : 2;
    echo isset($b->total) ? 1 : 2;
    echo $a->total ?? 1;
    echo $b->total ?? 1;
    echo $c->total ?? 1;
}

function written(WithoutGet $a, Open $b, WithGet $c): void
{
    $a->total = 1;
    $b->total = 1;
    $c->total = 1;
}

function in_union(WithoutGet|WithGet $a): void
{
    echo $a->total;
}
