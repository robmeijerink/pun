<?php

namespace PunCollectionMergeKeys;

use Illuminate\Database\Eloquent\Model;
use Illuminate\Support\Collection;

use function PHPStan\Testing\assertType;

final class Attachment
{
    public function __construct(public string $name)
    {
    }
}

/**
 * @param  Collection<array-key, Collection<int, Model>>  $byParent
 * @return Collection<int, Model>
 */
function branch(Collection $byParent, int|string|null $parentId = null): Collection
{
    $tree = collect();

    foreach ($byParent->get($parentId, collect()) as $record) {
        $tree->push($record);
        $tree = $tree->merge(branch($byParent, $record::class));
        assertType('Illuminate\Support\Collection<(int|string), mixed>', $tree);
    }
    assertType('Illuminate\Support\Collection<(int|string), mixed>', $tree);

    return $tree;
}

/**
 * @param  list<string>  $folders
 * @param  list<string>  $media
 * @return Collection<int, Attachment>
 */
function findFiles(array $folders, array $media): Collection
{
    $files = collect();

    if ($folders !== []) {
        $files = $files->merge(array_map(fn (string $name): Attachment => new Attachment($name), $folders));
        assertType('Illuminate\Support\Collection<(int|string), mixed>', $files);
    }
    assertType('Illuminate\Support\Collection<(int|string), mixed>', $files);

    if ($media !== []) {
        $files = $files->merge(array_map(fn (string $name): Attachment => new Attachment($name), $media));
    }
    assertType('Illuminate\Support\Collection<(int|string), mixed>', $files);

    return $files;
}

/**
 * A key type the PHPDoc writes as `int|string` is not benevolent, and `merge()` keeps it that way.
 *
 * @param  Collection<int|string, Attachment>  $strict
 * @param  Collection<string, Attachment>  $named
 * @param  Collection<int, Attachment>  $listed
 * @return Collection<int, Attachment>
 */
function strict(bool $merge, Collection $strict, Collection $named, Collection $listed): Collection
{
    assertType('Illuminate\Support\Collection<string, PunCollectionMergeKeys\Attachment>', $merge ? $named->merge($named) : $named);
    assertType('Illuminate\Support\Collection<int, PunCollectionMergeKeys\Attachment>', $merge ? $listed->merge($listed) : $listed);

    if ($merge) {
        $strict = $strict->merge($listed);
    }
    assertType('Illuminate\Support\Collection<int|string, PunCollectionMergeKeys\Attachment>', $strict);

    return $strict;
}
