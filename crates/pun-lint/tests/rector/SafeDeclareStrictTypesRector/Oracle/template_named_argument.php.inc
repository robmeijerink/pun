<?php

namespace Pun\Oracle\SafeStrict;

/**
 * @template T
 * @param T $first
 * @param T $second
 */
function wrap(mixed $first = null, mixed $second = null): void
{
}

/** @return array{int, int} */
function pair(): array
{
    return [1, 2];
}

wrap(second: pair());
