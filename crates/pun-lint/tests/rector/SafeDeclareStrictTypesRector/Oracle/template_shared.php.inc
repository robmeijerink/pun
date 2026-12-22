<?php

namespace Pun\Oracle\SafeStrict;

/**
 * @template T
 * @param T $first
 * @param T $second
 */
function wrap(mixed $first, mixed $second): void
{
}

function items(): array
{
    return [];
}

/** @return array{int, int} */
function pair(): array
{
    return [1, 2];
}

wrap(pair(), items());
-----
<?php

declare(strict_types=1);

namespace Pun\Oracle\SafeStrict;

/**
 * @template T
 * @param T $first
 * @param T $second
 */
function wrap(mixed $first, mixed $second): void
{
}

function items(): array
{
    return [];
}

/** @return array{int, int} */
function pair(): array
{
    return [1, 2];
}

wrap(pair(), items());
