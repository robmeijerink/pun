<?php

declare(strict_types=1);

/**
 * @param array{start: string, end: string, custom: bool} $range
 * @return array{start: string, end: string, custom: bool}
 */
function markCustom(array $range): array
{
    \PHPStan\dumpType(array_replace($range, ['custom' => true]));

    return array_replace($range, ['custom' => true]);
}

/**
 * @param array{name: string, label?: string} $item
 * @return array{name: string, label: string}
 */
function withLabel(array $item): array
{
    return array_replace($item, ['label' => $item['label'] ?? $item['name']]);
}

/**
 * @param array{name: string, label: string} $item
 * @param array{label?: int, extra?: bool} $patch
 * @return array{name: string, label: string}
 */
function patched(array $item, array $patch): array
{
    \PHPStan\dumpType(array_replace($item, $patch));

    return array_replace($item, $patch);
}
