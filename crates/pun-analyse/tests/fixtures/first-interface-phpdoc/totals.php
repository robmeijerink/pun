<?php

declare(strict_types=1);

namespace FirstInterfacePhpdoc;

interface ReadsTotals
{
    /** @return array{count: int, total: int} */
    public function totals(): array;
}

interface ReadsDetailedTotals
{
    /** @return array{count: int, filtered: int, total: int} */
    public function totals(): array;
}

final class DetailedFirst implements ReadsDetailedTotals, ReadsTotals
{
    public function totals(): array
    {
        return ['count' => 2, 'filtered' => 1, 'total' => 3];
    }
}

final class PlainFirst implements ReadsTotals, ReadsDetailedTotals
{
    public function totals(): array
    {
        return ['count' => 2, 'filtered' => 1, 'total' => 3];
    }
}

function show(DetailedFirst $detailed, PlainFirst $plain): void
{
    \PHPStan\dumpType($detailed->totals());
    \PHPStan\dumpType($plain->totals());
}
