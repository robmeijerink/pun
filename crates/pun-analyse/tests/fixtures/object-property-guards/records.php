<?php

declare(strict_types=1);

namespace ObjectPropertyGuards;

function address(object $record): mixed
{
    return isset($record->address) ? $record->address : null;
}

function start(mixed $meta): mixed
{
    if (is_object($meta) && isset($meta->range) && is_object($meta->range)) {
        return isset($meta->range->start) ? $meta->range->start : null;
    }

    return null;
}

function end(mixed $meta): mixed
{
    if (is_object($meta) && isset($meta->range) && is_object($meta->range)) {
        return $meta->range->end;
    }

    return null;
}

function name(mixed $record): ?string
{
    if (!is_object($record) || !is_string($record->name ?? null)) {
        return null;
    }

    return trim($record->name);
}

function nullName(object $record): mixed
{
    if (is_null($record->name ?? null)) {
        return $record->name;
    }

    return null;
}

function notNullName(object $record): mixed
{
    if (!is_null($record->name ?? null)) {
        return $record->name;
    }

    return null;
}

function defaultName(object $record): mixed
{
    if (is_string($record->name ?? 'none')) {
        return $record->name;
    }

    return null;
}
