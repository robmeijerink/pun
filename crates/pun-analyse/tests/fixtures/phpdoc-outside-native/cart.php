<?php

declare(strict_types=1);

namespace App;

/**
 * @template TKey of array-key
 * @template TValue
 * @implements \IteratorAggregate<TKey, TValue>
 */
final class Bag implements \IteratorAggregate
{
    /** @return \ArrayIterator<TKey, TValue> */
    public function getIterator(): \ArrayIterator
    {
        return new \ArrayIterator([]);
    }
}

class Amounts
{
    public function count(): int
    {
        return 0;
    }
}

final class LineAmounts extends Amounts
{
}

final class TaxBreakdown
{
    public Amounts $amounts;

    public function __construct()
    {
        $this->amounts = new Amounts();
    }
}

final class Cart
{
    /** @var null|Bag<int, TaxBreakdown> */
    public ?TaxBreakdown $taxBreakdown = null;

    /** @var null|Bag<TaxBreakdown> */
    public ?TaxBreakdown $oneArgument = null;

    /** @var Bag<int, string> */
    public ?Bag $bag = null;

    /** @var LineAmounts */
    public ?Amounts $amounts = null;

    /** @var list<int> */
    public ?array $ids = null;
}

function resetBreakdown(Cart $cart): int
{
    \PHPStan\dumpType($cart->taxBreakdown);
    $cart->taxBreakdown = new TaxBreakdown();
    \PHPStan\dumpType($cart->taxBreakdown);

    return $cart->taxBreakdown->amounts->count();
}

function documented(Cart $cart): void
{
    \PHPStan\dumpType($cart->oneArgument);
    \PHPStan\dumpType($cart->bag);
    \PHPStan\dumpType($cart->amounts);
    \PHPStan\dumpType($cart->ids);
}
