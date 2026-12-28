<?php

declare(strict_types=1);

namespace PunHigherOrderItems;

use Illuminate\Database\Eloquent\Model;
use Illuminate\Database\Eloquent\Relations\HasMany;
use Illuminate\Support\Collection;

use function PHPStan\Testing\assertType;

final class Category extends Model
{
}

/**
 * @property string $title
 * @property-write string $secret
 */
class Document extends Model
{
    /** @return HasMany<Category, $this> */
    public function categories(): HasMany
    {
        return $this->hasMany(Category::class);
    }

    public function label(): string
    {
        return '';
    }

    public function isActive(): bool
    {
        return true;
    }

    public function size(int $by = 1): int
    {
        return $by;
    }

    /** @phpstan-ignore missingType.return */
    public function untyped()
    {
        return $this->title;
    }
}

final class Folder
{
    public int $depth = 0;

    public function label(): int
    {
        return 0;
    }
}

enum Suit: string
{
    case Hearts = 'h';

    public function label(): string
    {
        return '';
    }
}

interface Named
{
    public function name(): string;
}

/** @param Collection<int, mixed> $items */
function mixedItems(Collection $items): void
{
    assertType('Illuminate\Support\Collection<(int|string), mixed>', $items->map->foo(1, 'two'));
    assertType('Illuminate\Support\Collection<int, mixed>', $items->filter->foo());
    assertType('Illuminate\Support\Collection<int, mixed>', $items->each->foo());
    assertType('int', $items->sum->foo());
    assertType('Illuminate\Support\Collection<int, mixed>', $items->flatMap->foo());
    assertType('Illuminate\Support\Collection<(int|string), mixed>', $items->keyBy->foo());
    assertType('Illuminate\Support\Collection<(int|string), Illuminate\Support\Collection<int, mixed>>', $items->groupBy->foo());
    assertType('bool', $items->contains->foo());
    assertType('Illuminate\Support\Collection<int, mixed>', $items->sortBy->foo());
    assertType('mixed', $items->first->foo());

    assertType('Illuminate\Support\Collection<(int|string), mixed>', $items->map->foo);
    assertType('Illuminate\Support\Collection<int, mixed>', $items->filter->foo);
    assertType('Illuminate\Support\Collection<int, mixed>', $items->each->foo);
    assertType('int', $items->sum->foo);
    assertType('Illuminate\Support\Collection<int, mixed>', $items->flatMap->foo);
    assertType('Illuminate\Support\Collection<(int|string), mixed>', $items->keyBy->foo);
    assertType('Illuminate\Support\Collection<(int|string), Illuminate\Support\Collection<int, mixed>>', $items->groupBy->foo);
    assertType('bool', $items->contains->foo);
    assertType('Illuminate\Support\Collection<int, mixed>', $items->sortBy->foo);

    assertType('bool', isset($items->filter->foo));
    assertType('1|Illuminate\Support\Collection<int, mixed>', $items->filter->foo ?? 1);
    assertType('Illuminate\Support\Collection<int, mixed>', $items->filter->foo);
    if (isset($items->each->foo)) {
        assertType('Illuminate\Support\Collection<int, mixed>', $items->each->foo);
    } else {
        assertType('Illuminate\Support\Collection<int, mixed>', $items->each->foo);
    }
}

/** @param Collection<int, Document> $documents */
function modelItems(Collection $documents): void
{
    assertType('Illuminate\Support\Collection<int, mixed>', $documents->flatMap->categories);
    assertType('Illuminate\Support\Collection<int, mixed>', $documents->flatMap->categories->map->only(['title', 'slug'])->values());
    assertType('Illuminate\Support\Collection<(int|string), string>', $documents->map->title);
    assertType('Illuminate\Support\Collection<int, PunHigherOrderItems\Document>', $documents->filter->title);
    assertType('Illuminate\Support\Collection<(int|string), mixed>', $documents->map->untyped());
    assertType('Illuminate\Support\Collection<(int|string), Illuminate\Support\Collection<int, PunHigherOrderItems\Document>>', $documents->groupBy->label());
    assertType('Illuminate\Support\Collection<int, Illuminate\Support\Collection<int, PunHigherOrderItems\Document>>', $documents->groupBy->size());
    assertType('Illuminate\Support\Collection<int, Illuminate\Support\Collection<int, PunHigherOrderItems\Document>>', $documents->groupBy->isActive());
    assertType('Illuminate\Support\Collection<(int|string), *NEVER*>', $documents->map->secret);
    assertType('Illuminate\Support\Collection<int, PunHigherOrderItems\Document>', $documents->filter->secret);
    $documents->map->missing();
    $documents->map->missing;
}

/**
 * @param Collection<int, array<string, mixed>> $arrays
 * @param Collection<int, Document|Folder> $either
 * @param Collection<int, Document|null> $nullable
 * @param Collection<int, Document&Named> $both
 * @param Collection<int, Suit> $suits
 */
function otherItems(Collection $arrays, Collection $either, Collection $nullable, Collection $both, Collection $suits): void
{
    $arrays->map->foo();
    $arrays->map->foo;
    assertType('Illuminate\Support\Collection<(int|string), int|string>', $either->map->label());
    assertType('Illuminate\Support\Collection<int, PunHigherOrderItems\Document|PunHigherOrderItems\Folder>', $either->filter->label());
    assertType('Illuminate\Support\Collection<(int|string), Illuminate\Support\Collection<int, PunHigherOrderItems\Document|PunHigherOrderItems\Folder>>', $either->groupBy->label());
    $either->map->size();
    $either->map->depth;
    $nullable->map->label();
    assertType('Illuminate\Support\Collection<(int|string), string>', $both->map->name());
    assertType('Illuminate\Support\Collection<(int|string), string>', $suits->map->label());
    $suits->map->missing();
}

/**
 * @template T
 * @template M of Model
 *
 * @param Collection<int, T> $items
 * @param Collection<int, M> $models
 */
function templateItems(Collection $items, Collection $models): void
{
    assertType('Illuminate\Support\Collection<(int|string), mixed>', $items->map->foo());
    assertType('Illuminate\Support\Collection<int, T (function PunHigherOrderItems\templateItems(), argument)>', $items->filter->foo);
    assertType('Illuminate\Support\Collection<int, M of Illuminate\Database\Eloquent\Model (function PunHigherOrderItems\templateItems(), argument)>', $models->filter->exists);
    $models->map->missing();
}
