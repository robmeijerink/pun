<?php

declare(strict_types=1);

use function PHPStan\dumpType;

final class Money
{
    public int $cents = 1;

    public function format(int $digits): string
    {
        return str_repeat('0', $digits);
    }

    public function nothing(): void {}
}

final class Bill
{
    public ?Money $total = null;

    public function __construct(public string $status, public Money $due, private int $secret = 1) {}

    public function total(): Money
    {
        return new Money();
    }

    public function secret(): int
    {
        return $this->secret;
    }
}

class Open
{
    public int $known = 1;
}

/** @template T */
final class Box
{
    /** @param T $inner */
    public function __construct(public mixed $inner) {}

    /** @return T */
    public function get(): mixed
    {
        return $this->inner;
    }
}

/** @property-read string $magic */
final class Magic
{
    public function __get(string $name): mixed
    {
        return $name;
    }
}

enum Suit: string
{
    case Hearts = 'H';
    case Spades = 'S';
}

/** @param Box<Bill> $box */
function properties(Bill $bill, ?Bill $maybe, Open $open, Box $box, Magic $magic, Suit $suit, Bill|Money $either): void
{
    expect(new Bill('paid', new Money()))->status->toBe('paid');
    expect($bill)->status->toBe('paid')->due->cents->toBe(1);
    dumpType(expect($bill)->due);
    dumpType(expect($bill)->due->cents);
    dumpType(expect($bill)->due->cents->toBe(1));
    dumpType(expect($bill)->due->cents->toBe(1)->status);
    dumpType(expect($bill)->total);
    dumpType(expect($bill)->total->cents);
    dumpType(expect($bill)->secret);
    dumpType(expect($maybe)->due);
    dumpType(expect($maybe)->due->toBe(1));
    dumpType(expect($open)->known);
    dumpType(expect($open)->unknown);
    dumpType(expect($box)->inner);
    dumpType(expect($box)->inner->status);
    dumpType(expect($magic)->magic);
    dumpType(expect($magic)->other);
    dumpType(expect($suit)->value);
    dumpType(expect($suit)->name);
    dumpType(expect($either)->cents);
    dumpType(expect($bill)->value);
    dumpType(expect($bill)->toBe($bill)->status);
}

function undefined_properties(Bill $bill, ?Bill $maybe): void
{
    dumpType(expect($bill)->missing);
    expect($bill)->missing->toBe(1);
    expect($bill)->due->missing->toBe(1);
    expect($maybe)->missing->toBe(1);
    expect('text')->missing->toBe(1);
}

/** @param array<string, int> $map */
function other_values(mixed $mixed, array $map, object $object): void
{
    dumpType(expect($mixed)->due);
    dumpType(expect($mixed)->due->toBe(1));
    dumpType(expect($object)->due);
    dumpType(expect($map)->due);
    expect(['seo' => ['index' => true]])->seo->index->toBeTrue();
}

/** @param Box<Bill> $box */
function methods(Bill $bill, ?Bill $maybe, Box $box): void
{
    dumpType(expect($bill)->total());
    dumpType(expect($bill)->total()->cents);
    dumpType(expect($bill)->total()->format(1));
    dumpType(expect($bill)->due->format(1));
    dumpType(expect($bill)->due->nothing());
    dumpType(expect($maybe)->total());
    dumpType(expect($box)->get());
    dumpType(expect($bill)->due->and($maybe));
    dumpType(expect($bill)->status->json());
    dumpType(expect($bill)->due->not);
    dumpType(expect($bill)->not->due);
    dumpType(expect($bill)->each->due);
    dumpType(expect($bill)->undefined());
    dumpType(expect($bill)->due->undefined());
}
