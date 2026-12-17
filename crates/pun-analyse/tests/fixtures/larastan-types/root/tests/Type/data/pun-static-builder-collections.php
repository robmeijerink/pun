<?php

declare(strict_types=1);

namespace PunStaticBuilderCollections;

use Illuminate\Database\Eloquent\Collection;
use Illuminate\Database\Eloquent\Model;

use function PHPStan\Testing\assertType;

class Post extends Model
{
    /** @return Collection<int, static> */
    public static function everything(): Collection
    {
        assertType('Illuminate\Database\Eloquent\Collection<int, static(PunStaticBuilderCollections\Post)>', static::query()->get());
        assertType('Illuminate\Database\Eloquent\Collection<int, static(PunStaticBuilderCollections\Post)>', static::query()->where('id', 1)->get());
        assertType('static(PunStaticBuilderCollections\Post)|null', static::query()->first());
        assertType('Illuminate\Database\Eloquent\Collection<int, static(PunStaticBuilderCollections\Post)>', static::query()->findMany([1]));
        assertType('Illuminate\Database\Eloquent\Collection<int, PunStaticBuilderCollections\Post>', Post::query()->get());
        assertType('Illuminate\Database\Eloquent\Collection<int, PunStaticBuilderCollections\Post>', self::query()->get());
        assertType('Illuminate\Database\Eloquent\Collection<int, PunStaticBuilderCollections\Post>', static::all());

        return static::query()->get();
    }

    /** @return Collection<int, static> */
    public function siblings(): Collection
    {
        assertType('Illuminate\Database\Eloquent\Collection<int, static(PunStaticBuilderCollections\Post)>', $this->newQuery()->get());

        return $this->newQuery()->get();
    }

    /** @return Collection<int, static> */
    public static function named(): Collection
    {
        return Post::query()->get();
    }

    public function other(self $other): void
    {
        assertType('Illuminate\Database\Eloquent\Collection<int, PunStaticBuilderCollections\Post>', $other->newQuery()->get());
    }
}

final class FinalPost extends Model
{
    /** @return Collection<int, static> */
    public function siblings(): Collection
    {
        assertType('Illuminate\Database\Eloquent\Collection<int, PunStaticBuilderCollections\FinalPost>', $this->newQuery()->get());

        return $this->newQuery()->get();
    }

    /** @return Collection<int, static> */
    public static function named(): Collection
    {
        return self::query()->get();
    }
}
