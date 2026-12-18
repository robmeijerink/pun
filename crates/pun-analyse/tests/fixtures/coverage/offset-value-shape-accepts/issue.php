<?php

declare(strict_types=1);

/** @return array{name: string, age: int} */
function fromInput(mixed $value): array
{
    if (! is_array($value) || ! is_string($value['name'] ?? null) || ! is_int($value['age'] ?? null)) {
        throw new InvalidArgumentException('Invalid input.');
    }

    return $value;
}

final class Holder
{
    /** @var array{id: int, name: string}|null */
    public ?array $value = null;
}

function fill(Holder $holder, mixed $data): void
{
    if (is_array($data) && isset($data['id'], $data['name']) && is_int($data['id']) && is_string($data['name'])) {
        $holder->value = $data;
    }
}

/** @param list<array{int, int}> $pairs */
function takesPairs(array $pairs): void
{
}

/** @param list<mixed> $raw */
function pairs(array $raw): void
{
    $valid = [];
    foreach ($raw as $entry) {
        if (! is_array($entry) || ! is_int($entry[0] ?? null) || ! is_int($entry[1] ?? null)) {
            throw new InvalidArgumentException('Invalid entry.');
        }
        $valid[] = $entry;
    }
    takesPairs($valid);
}
