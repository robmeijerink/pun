<?php

namespace PunEloquentBuilderMacroThis;

use App\PostBuilder;
use Illuminate\Database\Eloquent\Builder;
use Illuminate\Database\Eloquent\Collection;
use Illuminate\Database\Query\Builder as QueryBuilder;

use function PHPStan\Testing\assertType;

function test(): void
{
    Builder::macro('logSql', function (): Builder {
        assertType('Illuminate\Database\Eloquent\Builder', $this);

        return $this;
    });

    Builder::macro('emptyCollection', function (): Collection {
        assertType('Illuminate\Database\Eloquent\Model', $this->getModel());

        return $this->getModel()->newCollection();
    });

    PostBuilder::macro('postMacro', function (): void {
        assertType('App\PostBuilder', $this);
    });

    QueryBuilder::macro('queryMacro', function (): void {
        assertType('Illuminate\Database\Query\Builder', $this);
    });
}
