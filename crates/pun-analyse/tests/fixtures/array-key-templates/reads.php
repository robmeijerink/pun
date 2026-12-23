<?php

declare(strict_types=1);

namespace KeyReads;

/** @template T */
final class Box
{
    /** @param T $value */
    public function __construct(public mixed $value) {}
}

/** @param array<K of string, Box<K>> $boxes */
function writes(array $boxes, string $key): void
{
    if (isset($boxes['z'])) {
        \PHPStan\dumpType($boxes['z']);
        \PHPStan\dumpType($boxes);
    }
    foreach ($boxes as $name => $box) {
        \PHPStan\dumpType($name);
        \PHPStan\dumpType($box);
    }
    \PHPStan\dumpType($boxes[$key] ?? null);
    \PHPStan\dumpType(array_map(fn ($box) => $box->value, $boxes));
    $boxes['y'] = new Box('y');
    \PHPStan\dumpType($boxes);
    \PHPStan\dumpType($boxes['y']);
    \PHPStan\dumpType($boxes['x']);
}

/**
 * @param array<K of string, Box<K>> $boxes
 * @param array<K of string, K> $names
 */
function functions(array $boxes, array $names, string $key): void
{
    \PHPStan\dumpType(array_map(fn ($box) => $box, $boxes));
    \PHPStan\dumpType(array_filter($boxes));
    \PHPStan\dumpType(array_filter($boxes, fn ($box) => $box->value !== ''));
    \PHPStan\dumpType(array_merge($boxes, $boxes));
    \PHPStan\dumpType([...$boxes]);
    \PHPStan\dumpType($boxes + ['x' => 1]);
    \PHPStan\dumpType(array_flip($names));
    \PHPStan\dumpType(array_reverse($boxes));
    \PHPStan\dumpType(array_slice($boxes, 1));
    \PHPStan\dumpType(array_key_first($boxes));
    \PHPStan\dumpType(array_key_last($boxes));
    \PHPStan\dumpType(array_shift($boxes));
    \PHPStan\dumpType(array_pop($boxes));
    \PHPStan\dumpType(reset($boxes));
    \PHPStan\dumpType(current($boxes));
    \PHPStan\dumpType(array_search('a', $names, true));
    \PHPStan\dumpType(array_unique($names));
    \PHPStan\dumpType(array_combine($names, $boxes));
    \PHPStan\dumpType(array_chunk($boxes, 2));
    \PHPStan\dumpType(array_diff_key($boxes, ['x' => 1]));
    \PHPStan\dumpType(array_intersect_key($boxes, ['x' => 1]));
    \PHPStan\dumpType(implode(',', $names));
}

/** @param array<K of string, Box<K>> $boxes */
function unsets(array $boxes, string $key): void
{
    unset($boxes['x']);
    \PHPStan\dumpType($boxes);
    $boxes[$key] = new Box($key);
    \PHPStan\dumpType($boxes);
}

/** @param array<K of string, Box<K>> $boxes */
function checks(array $boxes): void
{
    if (array_key_exists('x', $boxes)) {
        \PHPStan\dumpType($boxes['x']);
    }
    foreach ($boxes as $name => $box) {
        $boxes[$name] = $box;
    }
    \PHPStan\dumpType($boxes);
}
