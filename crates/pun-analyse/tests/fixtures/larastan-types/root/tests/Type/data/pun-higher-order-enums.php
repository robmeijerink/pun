<?php

declare(strict_types=1);

namespace PunHigherOrderEnums;

use function PHPStan\Testing\assertType;

enum Status: string
{
    case Draft = 'draft';
    case Sent = 'sent';
}

enum Priority: int
{
    case Low = 1;
}

enum Unit
{
    case Only;
}

function values(): void
{
    assertType('Illuminate\Support\Collection<(int|string), \'draft\'|\'sent\'>', collect(Status::cases())->map->value);
    assertType('array<\'draft\'|\'sent\'>', collect(Status::cases())->map->value->all());
    assertType('Illuminate\Support\Collection<(int|string), \'Draft\'|\'Sent\'>', collect(Status::cases())->map->name);
    assertType('Illuminate\Support\Collection<(int|string), \'Only\'>', collect(Unit::cases())->map->name);
    assertType('int', collect(Priority::cases())->sum->value);
    assertType('Illuminate\Support\Collection<int, PunHigherOrderEnums\Status::Draft|PunHigherOrderEnums\Status::Sent>', collect(Status::cases())->filter->value);
}
