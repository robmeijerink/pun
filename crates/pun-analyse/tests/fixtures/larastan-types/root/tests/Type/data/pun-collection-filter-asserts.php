<?php

declare(strict_types=1);

namespace PunCollectionFilterAsserts;

use Illuminate\Support\Collection;
use stdClass;

use function PHPStan\Testing\assertType;

class Animal {}

final class Dog extends Animal {}

/**
 * @param Collection<int, string|null> $names
 * @param Collection<int, int|null> $counts
 * @param Collection<int, Animal|null> $animals
 * @param Collection<int, array{name: string|null}> $rows
 */
function filters(Collection $names, Collection $counts, Collection $animals, Collection $rows): void
{
    assertType('Illuminate\Support\Collection<int, string>', $names->filter(fn (?string $name): bool => filled($name)));
    assertType('Illuminate\Support\Collection<int, string>', $names->filter(function (?string $name): bool { return filled($name); }));
    assertType('Illuminate\Support\Collection<int, string|null>', $names->filter(static fn (?string $name): bool => ! filled($name)));
    assertType('Illuminate\Support\Collection<int, string|null>', $names->reject(fn (?string $name): bool => filled($name)));
    assertType('Illuminate\Support\Collection<int, string|null>', $names->filter(fn (?string $name): bool => blank($name)));
    assertType('Illuminate\Support\Collection<int, string>', $names->filter(fn (?string $name): bool => ! blank($name)));
    assertType('Illuminate\Support\Collection<int, int>', $counts->filter(fn (?int $count): bool => filled($count)));
    assertType('Illuminate\Support\Collection<int, array{name: string}>', $rows->filter(fn (array $row): bool => filled($row['name'])));
    assertType('Illuminate\Support\Collection<int, PunCollectionFilterAsserts\Animal>', $animals->filter(fn (?Animal $animal): bool => $animal instanceof Animal));
    assertType('Illuminate\Support\Collection<int, PunCollectionFilterAsserts\Dog>', $animals->filter(fn (?Animal $animal): bool => $animal instanceof Dog));
    assertType('Illuminate\Support\Collection<int, null>', $animals->reject(fn (?Animal $animal): bool => $animal instanceof Animal));
    assertType('Illuminate\Support\Collection<int, null>', $animals->filter(fn (?Animal $animal): bool => ! $animal instanceof Animal));
}

/**
 * @param  Collection<int, stdClass|null>  $items
 * @return Collection<int, stdClass>
 */
function objects(Collection $items): Collection
{
    return $items->filter(static fn (?stdClass $item): bool => $item instanceof stdClass);
}

/**
 * @param  Collection<int, string|null>  $items
 * @return Collection<int, string>
 */
function strings(Collection $items): Collection
{
    return $items
        ->filter(static fn (?string $item): bool => filled($item))
        ->map(static fn (string $item): string => trim($item));
}
