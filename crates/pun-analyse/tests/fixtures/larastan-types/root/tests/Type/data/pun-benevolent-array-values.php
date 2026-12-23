<?php

namespace PunBenevolentArrayValues;

use Illuminate\Support\Collection;

use function PHPStan\Testing\assertType;

/** @param Collection<string, string> $labels */
function show(Collection $labels): void
{
}

/** @param array<string, string> $labels */
function showArray(array $labels): void
{
}

/** @return array<string>|string */
function strict(): array|string
{
    return random_int(0, 1) === 1 ? 'a' : [];
}

/** @param Collection<int, string> $ids */
function collections(Collection $ids, bool $b): void
{
    $labels = $ids->mapWithKeys(fn (string $id, int $index): array => [$id => __('Item :number', ['number' => $index + 1])]);
    assertType('Illuminate\Support\Collection<string, (array|string)>', $labels);
    show($labels);

    assertType('Illuminate\Support\Collection<string, (array|string)>', $ids->mapWithKeys(fn (string $id) => [$id => __('Item')]));
    assertType('Illuminate\Support\Collection<string, (array|string)>', $ids->mapWithKeys(function (string $id): array {
        return [$id => __('Item')];
    }));
    assertType('Illuminate\Support\Collection<string, (array|string)>', $ids->flatMap(fn (string $id): array => [$id => __('Item')]));
    assertType('Illuminate\Support\Collection<int, non-empty-array<string, (array|string)>>', $ids->map(fn (string $id): array => [$id => __('Item')]));
    assertType('Illuminate\Support\Collection<string, (array|string)>', $ids->mapWithKeys(fn (string $id): array => [$id => $b ? __('Item') : strict()]));

    $strict = $ids->mapWithKeys(fn (string $id): array => [$id => strict()]);
    assertType('Illuminate\Support\Collection<string, array<string>|string>', $strict);
    show($strict);
    assertType('Illuminate\Support\Collection<string, 1|array|string>', $ids->mapWithKeys(fn (string $id): array => [$id => $b ? __('Item') : 1]));
    assertType('Illuminate\Support\Collection<string, 1|array|string>', $ids->mapWithKeys(fn (string $id): array => ['a' => __('Item'), 'b' => 1]));
}

/**
 * @param  list<string>  $ids
 * @param  array<string, string>  $names
 */
function arrays(array $ids, array $names, string $id, int $n): void
{
    assertType('non-empty-array<string, (array|string)>', [$id => __('Item')]);
    showArray([$id => __('Item')]);
    assertType('non-empty-array<int, (array|string)>', [$n => __('Item'), 'x']);
    assertType('non-empty-array<string, (array|string)>', [$id => __('Item'), $id.'x' => strict()]);
    assertType('non-empty-list<(array|string)>', [...$ids, __('Item')]);
    assertType('non-empty-array<string, (array|string)>', [...$names, 'a' => __('Item')]);

    assertType('non-empty-array<string, array<string>|string>', [$id => strict()]);
    showArray([$id => strict()]);
    assertType('non-empty-array<string, 1|array|string>', [$id => __('Item'), $id.'x' => 1]);

    foreach (['a' => __('Item'), 'b' => 1] as $value) {
        assertType('1|array|string', $value);
    }
    foreach (['a' => __('Item'), 'b' => 'c'] as $value) {
        assertType('(array|string)', $value);
    }
}
