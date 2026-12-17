<?php

declare(strict_types=1);

namespace PunRequiredModelNarrowing;

use Illuminate\Database\Eloquent\Model;

use function PHPStan\Testing\assertType;

/**
 * @phpstan-require-extends Model
 */
interface Labelled
{
    public function label(): string;
}

interface Plain
{
}

function label(?Model $record, mixed $id): ?string
{
    if (!$record instanceof Labelled || $id === null) {
        return null;
    }

    assertType('Illuminate\Database\Eloquent\Builder<Illuminate\Database\Eloquent\Model&PunRequiredModelNarrowing\Labelled>', $record::query());
    assertType('Illuminate\Database\Eloquent\Collection<int, Illuminate\Database\Eloquent\Model&PunRequiredModelNarrowing\Labelled>|(Illuminate\Database\Eloquent\Model&PunRequiredModelNarrowing\Labelled)|null', $record::query()->find($id));

    return $record::query()->find($id)?->label();
}

function types(?Model $record, Model&Labelled $labelled, mixed $id): void
{
    if ($record instanceof Plain) {
        assertType('Illuminate\Database\Eloquent\Collection<int, Illuminate\Database\Eloquent\Model&PunRequiredModelNarrowing\Plain>|(Illuminate\Database\Eloquent\Model&PunRequiredModelNarrowing\Plain)|null', $record::query()->find($id));
    }
    if ($record instanceof Labelled) {
        assertType('(Illuminate\Database\Eloquent\Model&PunRequiredModelNarrowing\Labelled)|null', $record::query()->find(1));
    }
    assertType('Illuminate\Database\Eloquent\Collection<int, Illuminate\Database\Eloquent\Model&PunRequiredModelNarrowing\Labelled>|(Illuminate\Database\Eloquent\Model&PunRequiredModelNarrowing\Labelled)|null', $labelled::query()->find($id));
}
