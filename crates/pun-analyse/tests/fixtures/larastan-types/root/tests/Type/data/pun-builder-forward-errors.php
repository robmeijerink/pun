<?php

namespace PunBuilderForwardErrors;

use Illuminate\Database\Eloquent\Builder;
use Illuminate\Database\Eloquent\Model;
use Illuminate\Database\Eloquent\Relations\HasMany;

class Author extends Model
{
    /** @return HasMany<Comment, $this> */
    public function comments(): HasMany
    {
        return $this->hasMany(Comment::class);
    }
}

class Comment extends Model {}

/** @extends Builder<Author> */
class AuthorBuilder extends Builder {}

/** @param Builder<Author> $builder */
function forwarded(Builder $builder, AuthorBuilder $custom, Author $author): void
{
    $builder->orderBy();
    $builder->limit('x');
    $custom->orderBy();
    $custom->limit('x');
    $author->comments()->orderBy();
    Author::query()->whereIn('id');
    Author::orderBy();
    $builder->toBase()->orderBy();
}
