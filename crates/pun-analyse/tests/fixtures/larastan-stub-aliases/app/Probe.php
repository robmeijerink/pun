<?php

declare(strict_types=1);

namespace App;

use Illuminate\Database\Eloquent\Builder;
use Illuminate\Database\Eloquent\Model;
use Illuminate\Database\Eloquent\Relations\HasMany;
use Illuminate\Database\Eloquent\Relations\MorphTo;

use function PHPStan\dumpType;

final class Post extends Model
{
    /** @return HasMany<Comment, $this> */
    public function comments(): HasMany
    {
        return $this->hasMany(Comment::class);
    }
}

final class Video extends Model {}

final class Comment extends Model
{
    /** @return MorphTo<Model, $this> */
    public function commentable(): MorphTo
    {
        return $this->morphTo();
    }
}

final class Probe
{
    /**
     * @param Builder<Comment> $builder
     * @param HasMany<Comment, Post> $relation
     * @param list<class-string<Post>> $classes
     * @param array<string, class-string<Post>> $keyed
     */
    public function accepted(Builder $builder, HasMany $relation, string $class, array $classes, array $keyed): void
    {
        $builder->hasMorph('commentable', [Post::class]);
        $builder->doesntHaveMorph('commentable', Post::class);
        $builder->whereHasMorph('commentable', [Post::class, Video::class]);
        $builder->whereHasMorph('commentable', [$class]);
        $builder->orWhereHasMorph('commentable', '*');
        $builder->whereDoesntHaveMorph('commentable', $classes);
        $builder->orWhereDoesntHaveMorph('commentable', ['post']);
        $builder->whereMorphRelation('commentable', [$class], 'title', 'x');
        $builder->orWhereMorphRelation('commentable', [Post::class], 'title', 'x');
        $builder->whereMorphDoesntHaveRelation('commentable', [Post::class], 'title', 'x');
        $builder->orWhereMorphDoesntHaveRelation('commentable', [Post::class], 'title', 'x');
        $relation->whereHasMorph('commentable', [Post::class]);
        $relation->whereHasMorph('commentable', [$class]);
        Comment::query()->whereHasMorph('commentable', [Post::class]);
        (new Post)->comments()->whereHasMorph('commentable', [Post::class]);
        $builder->whereHasMorph('commentable', $keyed);
    }

    /**
     * @param Builder<Comment> $builder
     * @param HasMany<Comment, Post> $relation
     * @param class-string<Post> $class
     * @param list<class-string<Post>> $classes
     * @param class-string $any
     */
    public function callbacks(Builder $builder, HasMany $relation, string $class, array $classes, string $type, string $any, mixed $mixed): void
    {
        $builder->whereHasMorph('commentable', [Post::class], function ($query, $type) {
            dumpType($query);
            dumpType($type);
        });
        $builder->whereHasMorph('commentable', [Post::class, Video::class], fn ($query) => dumpType($query));
        // forwarded to the builder: the closure is typed before the arguments beside it
        $relation->whereHasMorph('commentable', [Post::class], fn ($query) => dumpType($query));
        Comment::whereHasMorph('commentable', [Post::class, Video::class], fn ($query) => dumpType($query));
        Comment::whereHasMorph('commentable', Post::class, function ($query, $type) {
            dumpType($query);
            dumpType($type);
            $query->missing();
        });
        Comment::whereHasMorph('commentable', $class, fn ($query) => dumpType($query));
        Comment::whereHasMorph('commentable', $classes, fn ($query) => dumpType($query));
        Comment::whereHasMorph('commentable', ['x' => $class], fn ($query) => dumpType($query));
        Comment::whereHasMorph('commentable', '*', fn ($query) => dumpType($query));
        Comment::whereHasMorph('commentable', [$type], fn ($query) => dumpType($query));
        Comment::whereHasMorph('commentable', array_reverse($classes), fn ($query) => dumpType($query));
        Comment::whereMorphRelation('commentable', ['App\Post'], fn ($query) => dumpType($query));
        Comment::whereHasMorph('commentable', [...$classes, Video::class], fn ($query) => dumpType($query));
        Comment::whereHasMorph('commentable', [$any], fn ($query) => dumpType($query));
        Comment::whereHasMorph('commentable', $mixed, fn ($query) => dumpType($query));
    }

    /**
     * @param Builder<Comment> $builder
     * @param list<int> $ints
     */
    public function rejected(Builder $builder, array $ints): void
    {
        $builder->hasMorph('commentable', 1);
        $builder->doesntHaveMorph('commentable', 1);
        $builder->whereHasMorph('commentable', 1);
        $builder->orWhereHasMorph('commentable', 1);
        $builder->whereDoesntHaveMorph('commentable', 1);
        $builder->orWhereDoesntHaveMorph('commentable', 1);
        $builder->whereMorphRelation('commentable', 1, 'title');
        $builder->orWhereMorphRelation('commentable', 1, 'title');
        $builder->whereMorphDoesntHaveRelation('commentable', 1, 'title');
        $builder->orWhereMorphDoesntHaveRelation('commentable', 1, 'title');
        $builder->whereHasMorph('commentable', $ints);
    }
}
