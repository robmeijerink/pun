<?php

declare(strict_types=1);

namespace ClosureNarrowedArrayReturns;

use function PHPStan\dumpType;

final class Keys
{
    /**
     * @param list<mixed> $keys
     * @return array<mixed>|null
     */
    public function find(array $keys, string $id): ?array
    {
        $first = fn (array $items): ?array => array_values(array_filter($items, fn (mixed $item): bool => \is_array($item) && ($item['id'] ?? null) === $id))[0] ?? null;
        dumpType($first($keys));

        return $first($keys) ?? $first(array_reverse($keys));
    }
}

/** @param list<mixed> $keys */
function filtered(array $keys, string $id): void
{
    dumpType(array_filter($keys, fn (mixed $item): bool => \is_array($item) && ($item['id'] ?? null) === $id));
    dumpType(array_filter($keys, fn (mixed $item): bool => \is_array($item) && ($item['id'] ?? null) === 'x')[0] ?? null);
}

/**
 * @param array{id?: string} $shape
 * @param array<string, int> $map
 */
function returned(mixed $value, array $shape, array $map): void
{
    dumpType((fn (): ?array => is_array($value) && isset($value['id']) ? $value : null)());
    dumpType((fn (): ?array => is_array($value) && $value !== [] ? $value : null)());

    // the keys and values of a typed array stay
    dumpType((fn (): ?array => $shape ?: null)());
    dumpType((fn (): ?array => isset($map['id']) ? $map : null)());

    // a declared type without an array, or a body without one
    dumpType((fn (): ?int => is_array($value) && isset($value['id']) ? 1 : null)());
    dumpType((fn (): array => is_string($value) ? $value : 1)());
}
