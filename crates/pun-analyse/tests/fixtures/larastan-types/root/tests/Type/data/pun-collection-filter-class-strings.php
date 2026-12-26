<?php

namespace PunCollectionFilterClassStrings;

use Illuminate\Support\Collection;

use function PHPStan\Testing\assertType;

abstract class Preference
{
}

/** @param Collection<int, string> $classes */
function test(Collection $classes): void
{
    assertType('Illuminate\Support\Collection<int, class-string<PunCollectionFilterClassStrings\Preference>>', $classes->filter(static fn (string $class): bool => is_subclass_of($class, Preference::class)));
    assertType('Illuminate\Support\Collection<int, class-string<PunCollectionFilterClassStrings\Preference>>', $classes->filter(static fn (string $class): bool => is_subclass_of($class, Preference::class) && ! (new \ReflectionClass($class))->isAbstract()));
    assertType('Illuminate\Support\Collection<int, class-string<PunCollectionFilterClassStrings\Preference>>', $classes->filter(static fn (string $class): bool => is_a($class, Preference::class, true)));
    assertType('Illuminate\Support\Collection<int, string>', $classes->filter(static fn (string $class): bool => $class !== Preference::class && strlen($class) < 5));
}
