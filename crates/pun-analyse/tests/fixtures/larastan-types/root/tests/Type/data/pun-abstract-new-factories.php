<?php

namespace PunAbstractNewFactories;

use Illuminate\Database\Eloquent\Factories\Factory;
use Illuminate\Database\Eloquent\Factories\HasFactory;
use Illuminate\Database\Eloquent\Model;

use function PHPStan\Testing\assertType;

/** @extends Factory<Post> */
final class PostFactory extends Factory
{
    protected $model = Post::class;

    public function definition(): array
    {
        return ['title' => 'Hello'];
    }
}

/** @property string $title */
final class Post extends Model
{
    /** @use HasFactory<PostFactory> */
    use HasFactory;

    /** @return Factory<Post> */
    protected static function newFactory(): Factory
    {
        return PostFactory::new();
    }
}

/** @property string $title */
final class Draft extends Model
{
    /** @phpstan-ignore missingType.generics */
    use HasFactory;

    /** @return Factory<Draft> */
    protected static function newFactory(): Factory
    {
        /** @phpstan-ignore return.type */
        return PostFactory::new();
    }
}

final class Author extends Model
{
}

function titleOfNewPost(): string
{
    assertType('PunAbstractNewFactories\PostFactory', Post::factory());
    assertType('PunAbstractNewFactories\Post', Post::factory()->create());
    assertType('Illuminate\Database\Eloquent\Collection<int, PunAbstractNewFactories\Post>', Post::factory(3)->create());

    return Author::withoutEvents(fn () => Post::factory()->create())->title;
}

function titleOfNewDraft(): string
{
    // neither newFactory(), the naming convention nor an unbound HasFactory names a concrete factory
    $draft = Draft::factory()->create();
    assertType('mixed', $draft);

    return $draft->title;
}
