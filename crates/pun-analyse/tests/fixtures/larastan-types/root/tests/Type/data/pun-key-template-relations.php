<?php

declare(strict_types=1);

namespace PunKeyTemplateRelations;

use Closure;
use Illuminate\Database\Eloquent\Model;
use Illuminate\Database\Eloquent\Relations\BelongsTo;
use Illuminate\Database\Eloquent\Relations\BelongsToMany;
use Illuminate\Database\Eloquent\SoftDeletes;

use function PHPStan\Testing\assertType;

final class Author extends Model
{
    use SoftDeletes;
}

final class Tag extends Model {}

final class Post extends Model
{
    /** @return BelongsTo<Author, $this> */
    public function author(): BelongsTo
    {
        return $this->belongsTo(Author::class);
    }

    /** @return BelongsToMany<Tag, $this> */
    public function tags(): BelongsToMany
    {
        return $this->belongsToMany(Tag::class);
    }
}

/** @template TModel of Model */
final class Loader
{
    /** @param class-string<TModel> $model */
    public function __construct(public string $model) {}

    /** @param string|array<TRelation of int|string, (Closure(relation-of<TModel, TRelation>): mixed)|string|array<mixed>> $relations */
    public function load(string|array $relations): void {}
}

/** @param Loader<Post> $loader */
function loads(Loader $loader): void
{
    $loader->load([
        'tags',
        'author' => function ($query) {
            assertType('Illuminate\Database\Eloquent\Relations\BelongsTo<PunKeyTemplateRelations\Author, PunKeyTemplateRelations\Post>', $query);
            $query->withTrashed();
        },
        'tags' => function ($query) {
            assertType("Illuminate\Database\Eloquent\Relations\BelongsToMany<PunKeyTemplateRelations\Tag, PunKeyTemplateRelations\Post, Illuminate\Database\Eloquent\Relations\Pivot, 'pivot'>", $query);
            $query->withPivot('position');
        },
    ]);
    $loader->load(['tags' => fn ($query) => $query->withTrashed()]);
    $loader->load(['missing' => function ($query) {
        assertType('Illuminate\Database\Eloquent\Relations\Relation<*, *, *>', $query);
        $query->withTrashed();
    }]);
}
