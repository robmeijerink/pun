<?php

declare(strict_types=1);

namespace PunRawCollectionKeys;

use Illuminate\Database\Eloquent\Model;
use Illuminate\Support\Collection;

/**
 * @property ?Collection $attribute_data
 */
class Product extends Model
{
}

/** @return Collection<string, mixed> */
function rewrapped(Product $product): Collection
{
    return new Collection(($product->attribute_data ?? collect())->all());
}

/** @return Collection<string, mixed> */
function direct(Product $product): Collection
{
    return $product->attribute_data ?? collect();
}

/** @return Collection<int, mixed> */
function intKeys(Product $product): Collection
{
    return new Collection(($product->attribute_data ?? collect())->all());
}

/**
 * @param array<int|string, mixed> $items
 * @return Collection<string, mixed>
 */
function explicitKeys(array $items): Collection
{
    return new Collection($items);
}

/** @return Collection<bool, mixed> */
function boolKeys(Product $product): Collection
{
    return new Collection(($product->attribute_data ?? collect())->all());
}

function asserted(Product $product): void
{
    \PHPStan\Testing\assertType('Illuminate\Support\Collection<(int|string), mixed>', new Collection(($product->attribute_data ?? collect())->all()));
    \PHPStan\Testing\assertType('Illuminate\Support\Collection<(int|string), mixed>', new Collection(collect()->all()));
}
