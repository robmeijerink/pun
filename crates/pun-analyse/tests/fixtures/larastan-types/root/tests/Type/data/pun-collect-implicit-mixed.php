<?php

namespace PunCollectImplicitMixed;

use Illuminate\Support\Collection;

use function PHPStan\Testing\assertType;

/**
 * @property ?Collection $attribute_data
 */
class Holder
{
    public function __get(string $name): mixed
    {
        return null;
    }
}

/** @template T */
class Box
{
    /** @return array<T> */
    public function all(): array
    {
        return [];
    }
}

/**
 * @template T
 *
 * @param  T|null  $value
 * @return Box<T>
 */
function box($value = null): Box
{
    throw new \LogicException();
}

class ParentType {}

class ChildType extends ParentType {}

function takesString(string $s): void {}

/**
 * @param  Collection<int, string>  $typed
 */
function test(bool $b, Holder $p, Collection $raw, Collection $typed, Box $rawBox): void
{
    assertType('Illuminate\Support\Collection<(int|string), mixed>', collect());
    assertType('array', collect()->all());
    assertType('array', collect([])->all());
    assertType('array<mixed>', collect()->toArray());
    assertType('array<mixed>', $raw->all());
    assertType('Illuminate\Support\Collection', $p->attribute_data ?? collect());
    assertType('array<mixed>', ($p->attribute_data ?? collect())->all());
    assertType('Illuminate\Support\Collection', $b ? collect() : $raw);
    assertType('Illuminate\Support\Collection', $b ? $typed : $raw);
    assertType('Illuminate\Support\Collection', $b ? $raw : $typed);
    assertType('array<mixed>', box()->all());
    assertType('array<mixed>', $rawBox->all());
    takesString(collect()->all());
    takesString($raw->all());
    takesString(($p->attribute_data ?? collect())->all());
    assertType('Illuminate\\Support\\Collection<int, PunCollectImplicitMixed\\ParentType>', collect([new ParentType()])->push(new ChildType()));
}
