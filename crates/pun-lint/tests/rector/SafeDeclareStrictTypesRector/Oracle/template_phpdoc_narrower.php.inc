<?php

namespace Pun\Oracle\SafeStrict;

/**
 * @template T
 * @param T $value
 */
function wrap(mixed $value): void
{
}

/** @return array{int, int} */
function pair(): array
{
    return [1, 2];
}

wrap(pair());
