<?php

declare(strict_types=1);

namespace App;

/** @template T */
class Coll
{
    public function count(): int
    {
        return 0;
    }
}

class TaxBreakdown
{
    /** @var Coll<int> */
    public Coll $amounts;

    public function __construct()
    {
        $this->amounts = new Coll();
    }
}

interface Shape {}

class Circle implements Shape {}

class Other {}

class Cart
{
    /** @var null|Coll<TaxBreakdown> */
    public ?TaxBreakdown $taxBreakdown = null;

    /** @var int */
    public string $scalar = '';

    /** @var mixed */
    public Circle $mixedDoc;

    /** @var iterable<int> */
    public array $iterableDoc = [];

    /** @var Circle */
    public Shape $subclass;

    /** @var Other|Circle */
    public Shape $partial;

    /** @var Other */
    public Shape|int $unionNative = 0;

    /** @var array<int, Other> */
    public array $array = [];

    /** @var Circle|null */
    public Shape $nullableDoc;

    /** @var Coll<int> */
    public static ?TaxBreakdown $shared = null;

    /** @var Circle */
    public static Shape $sharedSubclass;
}

function resetBreakdown(Cart $cart): void
{
    \PHPStan\dumpType($cart->taxBreakdown);
    $cart->taxBreakdown = new TaxBreakdown();
    \PHPStan\dumpType($cart->taxBreakdown);
    $cart->taxBreakdown->amounts->count();
}

function reads(Cart $cart): void
{
    \PHPStan\dumpType($cart->scalar);
    \PHPStan\dumpType($cart->mixedDoc);
    \PHPStan\dumpType($cart->iterableDoc);
    \PHPStan\dumpType($cart->subclass);
    \PHPStan\dumpType($cart->partial);
    \PHPStan\dumpType($cart->unionNative);
    \PHPStan\dumpType($cart->array);
    \PHPStan\dumpType($cart->nullableDoc);
    \PHPStan\dumpType(Cart::$shared);
    \PHPStan\dumpType(Cart::$sharedSubclass);
}

function writes(Cart $cart): void
{
    $cart->scalar = 'text';
    $cart->partial = new Circle();
    Cart::$shared = new TaxBreakdown();
    \PHPStan\dumpType(Cart::$shared);
    Cart::$shared->amounts->count();
}

/** @template T of object */
class Box
{
    /** @var T */
    public object $item;

    public string $plain = '';

    public $untyped;

    public function __construct(object $item)
    {
        $this->item = $item;
    }
}

/** @param Box<Circle> $box */
function others(Box $box): void
{
    \PHPStan\dumpType($box->item);
    \PHPStan\dumpType($box->plain);
    \PHPStan\dumpType($box->untyped);
}

class Coercions
{
    /** @var int */
    public float $float = 0.0;

    /** @var callable(int): string */
    public \Closure $closure;

    /** @var null */
    public string $onlyNull = '';

    public function __construct()
    {
        $this->closure = static fn (int $i): string => (string) $i;
    }
}

class Specific extends Circle {}

class Holder extends Circle
{
    /** @var Specific */
    public parent $value;

    /** @var Other */
    public parent $unrelated;

    public function __construct()
    {
        $this->value = new Specific();
        $this->unrelated = new Circle();
    }
}

/**
 * @template TInt of int
 * @template TShape of Shape
 */
class Bounds
{
    /** @var TInt */
    public string $string = '';

    /** @var TShape */
    public Shape $shape;

    /** @param TShape $shape */
    public function __construct(Shape $shape)
    {
        $this->shape = $shape;
    }
}

/**
 * @param Bounds<int, Circle> $bounds
 */
function decisions(Coercions $coercions, Holder $holder, Bounds $bounds): void
{
    \PHPStan\dumpType($coercions->float);
    \PHPStan\dumpType($coercions->closure);
    \PHPStan\dumpType(($coercions->closure)(1));
    \PHPStan\dumpType($coercions->onlyNull);
    \PHPStan\dumpType($holder->value);
    \PHPStan\dumpType($holder->unrelated);
    \PHPStan\dumpType($bounds->string);
    \PHPStan\dumpType($bounds->shape);
}

class Invokable
{
    public function __invoke(int $value): string
    {
        return (string) $value;
    }
}

trait HoldsSpecific
{
    /** @var Specific */
    public parent $traitValue;
}

class TraitHolder extends Circle
{
    use HoldsSpecific;

    /** @var Invokable */
    public \Closure $invokable;

    /** @var callable-string */
    public \Closure $callableString;

    /** @var callable-object */
    public \Closure $callableObject;

    /** @var array&callable */
    public \Closure $callableArray;
}

function callables(TraitHolder $holder): void
{
    \PHPStan\dumpType($holder->traitValue);
    \PHPStan\dumpType($holder->invokable);
    \PHPStan\dumpType($holder->callableString);
    \PHPStan\dumpType($holder->callableObject instanceof \Closure);
    \PHPStan\dumpType($holder->callableArray);
}

/** @template TInt of int */
class Edges
{
    /** @var never */
    public string $never;

    /** @var TInt */
    public float $float = 0.0;
}

/** @param Edges<int> $edges */
function edges(Edges $edges): void
{
    \PHPStan\dumpType($edges->never);
    \PHPStan\dumpType($edges->float);
}

class Numbers
{
    /** @var numeric */
    public float|string $numeric = 0.0;
}

function numbers(Numbers $numbers): void
{
    \PHPStan\dumpType($numbers->numeric);
}

/**
 * @template TNullable of string|null
 * @template TInt of string|int
 */
class NullableBounds
{
    /** @var TNullable */
    public string $alone = '';

    /** @var TInt */
    public string $notNull = '';

    /** @var TNullable|null */
    public string $orNull = '';

    /** @var TNullable|int */
    public string|int $inUnion = '';

    /** @var TNullable|int|null */
    public string|int $withNull = '';
}

/** @param NullableBounds<'literal', 'literal'> $bounds */
function nullableBounds(NullableBounds $bounds): void
{
    \PHPStan\dumpType($bounds->alone);
    \PHPStan\dumpType($bounds->notNull);
    \PHPStan\dumpType($bounds->orNull);
    \PHPStan\dumpType($bounds->inUnion);
    \PHPStan\dumpType($bounds->withNull);
}

/**
 * @template TOuter of string|null
 * @template TInner of TOuter
 * @template TNull of null
 */
class TemplateChains
{
    /** @var TInner */
    public string $nested = '';

    /** @var TNull */
    public string $onlyNull = '';
}

/** @param TemplateChains<'literal'|null, 'literal', null> $chains */
function templateChains(TemplateChains $chains): void
{
    \PHPStan\dumpType($chains->nested);
    \PHPStan\dumpType($chains->onlyNull);
}
