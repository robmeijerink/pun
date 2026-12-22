<?php

namespace Pun\Oracle\SafeStrict;

/**
 * @template T
 * @param T $first
 * @param T $second
 */
function wrap(mixed $first, mixed $second = 1.5): void
{
}

/** @return int<1, 5> */
function count(): int
{
    return 1;
}

wrap(count());
