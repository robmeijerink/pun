<?php

namespace Pun\Oracle\SafeStrict;

/**
 * @template T
 * @param T ...$values
 */
function wrap(mixed ...$values): void
{
}

/** @return array{int, int} */
function pair(): array
{
    return [1, 2];
}

wrap(1, pair());
