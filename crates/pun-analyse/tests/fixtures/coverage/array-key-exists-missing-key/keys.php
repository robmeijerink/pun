<?php

declare(strict_types=1);

namespace ArrayKeyExistsMissingKey;

class Cache
{
    /** @var array<mixed> */
    private array $cached = [];

    private array $native = [];

    public function cached(): mixed
    {
        if (array_key_exists('url', $this->cached)) {
            return $this->cached['url'];
        }
        return $this->cached['url'];
    }

    public function native(): mixed
    {
        if (!array_key_exists('url', $this->native)) {
            return $this->native['url'];
        }
        return null;
    }
}

/**
 * @param array<mixed> $local
 * @param array<array-key, int> $keys
 * @param array<mixed, int> $ints
 * @param array<string, mixed> $strings
 * @param array{url?: string, id: int} $shape
 */
function f(array $local, array $keys, array $ints, array $strings, array $shape, string $k): void
{
    if (!array_key_exists('url', $local)) {
        \PHPStan\dumpType($local);
        echo $local['url'];
        echo $local['other'];
    }
    if (!array_key_exists(5, $local)) {
        \PHPStan\dumpType($local);
        echo $local[5];
    }
    if (!array_key_exists('url', $keys)) {
        \PHPStan\dumpType($keys);
        echo $keys['url'];
    }
    if (!array_key_exists('url', $ints)) {
        echo $ints['url'];
    }
    if (!array_key_exists('url', $strings)) {
        \PHPStan\dumpType($strings);
        echo $strings['url'];
    }
    if (!array_key_exists('url', $shape)) {
        echo $shape['url'];
    }
    if (!array_key_exists($k, $local)) {
        echo $local[$k];
    }
    if (!isset($local['id'])) {
        echo $local['id'];
    }
}

/**
 * @param array<mixed> $local
 * @param array<array-key, int> $keys
 */
function several(array $local, array $keys): void
{
    if (!array_key_exists('x', $local) && !array_key_exists('y', $local)) {
        \PHPStan\dumpType($local);
        echo $local['x'];
        echo $local['y'];
    }
    if (!array_key_exists('x', $keys) && !array_key_exists('y', $keys)) {
        \PHPStan\dumpType($keys);
        echo $keys['x'];
        echo $keys['y'];
    }
}
