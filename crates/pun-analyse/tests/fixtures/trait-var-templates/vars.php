<?php

declare(strict_types=1);

namespace TraitVarTemplates;

class Apple {}

class Pear {}

/** @template T */
final class Box
{
    /** @param list<T> $items */
    public function __construct(public array $items) {}
}

/** @template TRow of object */
trait MakesRows
{
    /** @return Box<TRow> */
    public function makeMany(): Box
    {
        /** @var list<TRow> $rows */
        $rows = [];

        return new Box($rows);
    }

    /** @return Box<TRow> */
    public function makeWrong(): Box
    {
        /** @var list<Pear> $rows */
        $rows = [];

        return new Box($rows);
    }
}

final class AppleMaker
{
    /** @use MakesRows<Apple> */
    use MakesRows;
}

final class AnyMaker
{
    use MakesRows;
}

/** @return Box<Apple> */
function apples(AppleMaker $maker): Box
{
    return $maker->makeMany();
}

/** @return Box<Pear> */
function pears(AppleMaker $maker): Box
{
    return $maker->makeMany();
}
