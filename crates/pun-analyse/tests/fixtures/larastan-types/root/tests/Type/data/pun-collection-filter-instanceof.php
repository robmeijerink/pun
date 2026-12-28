<?php

declare(strict_types=1);

namespace PunCollectionFilterInstanceof;

use Illuminate\Support\Collection;

use function PHPStan\Testing\assertType;

interface Fixer
{
    public function getName(): string;
}

interface HasDeps
{
    /** @return array<string, string> */
    public function deps(): array;
}

class Base {}

final class Child extends Base {}

final class Sealed {}

/**
 * @param Collection<int, Fixer> $fixers
 * @param Collection<int, Base> $bases
 * @param Collection<int, Sealed> $sealed
 */
function test(Collection $fixers, Collection $bases, Collection $sealed): void
{
    assertType('Illuminate\Support\Collection<int, PunCollectionFilterInstanceof\Fixer&PunCollectionFilterInstanceof\HasDeps>', $fixers->filter(fn ($f) => $f instanceof HasDeps));
    assertType('Illuminate\Support\Collection<int, PunCollectionFilterInstanceof\Base&PunCollectionFilterInstanceof\HasDeps>', $bases->filter(fn (Base $b) => $b instanceof HasDeps));
    assertType('Illuminate\Support\Collection<int, PunCollectionFilterInstanceof\Child>', $bases->filter(fn ($b) => $b instanceof Child));
    assertType('Illuminate\Support\Collection<int, *NEVER*>', $sealed->filter(fn ($s) => $s instanceof HasDeps));
    assertType('Illuminate\Support\Collection<int, PunCollectionFilterInstanceof\Base~PunCollectionFilterInstanceof\Child>', $bases->reject(fn ($b) => $b instanceof Child));
    assertType('Illuminate\Support\Collection<int, PunCollectionFilterInstanceof\Fixer>', $fixers->reject(fn ($f) => $f instanceof HasDeps));
}
