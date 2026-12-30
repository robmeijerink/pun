<?php

namespace ArrayKeyExistsMixed;

function text(string $value): void
{
    echo $value;
}

/** @param array<mixed> $a */
function anyKey(array $a, string $key): void
{
    if (array_key_exists('k', $a)) {
        text($a['k']);
        text($a['other']);
        text($a[$key]);
    }
    text($a['q']);
}

/** @param array<string, mixed> $a */
function stringKey(array $a, string $key): void
{
    if (array_key_exists('k', $a)) {
        text($a['k']);
        text($a['other']);
        text($a[$key]);
    }
    text($a['q']);
    if (isset($a['k'])) {
        text($a['k']);
        text($a['other']);
    }
}

/** @param array<string, array<string, mixed>> $a */
function nested(array $a): void
{
    if (array_key_exists('k', $a) && array_key_exists('j', $a['k'])) {
        text($a['k']['j']);
        text($a['k']['other']);
    }
}

/** @param array<string, mixed> $a */
function kept(array $a): void
{
    if (! array_key_exists('k', $a)) {
        return;
    }
    $a['n'] = 'x';
    text($a['n']);
    text($a['other']);
}

/** @param array<string, int>|null $a */
function written(?array $a, string $key): int
{
    $a['x'] = 1;

    return $a['x'] + ($a[$key] ?? 0);
}
