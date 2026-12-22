<?php

namespace Pun\Oracle\SafeStrict;

/**
 * @template T
 * @param T $value
 */
function wrap(mixed $value): void
{
}

/** @return array<mixed> */
function items(): array
{
    return [];
}

function untyped($a, mixed $b): void
{
    wrap($a);
    wrap($b);
}

wrap(items());
wrap([1, "a"]);
-----
<?php

declare(strict_types=1);

namespace Pun\Oracle\SafeStrict;

/**
 * @template T
 * @param T $value
 */
function wrap(mixed $value): void
{
}

/** @return array<mixed> */
function items(): array
{
    return [];
}

function untyped($a, mixed $b): void
{
    wrap($a);
    wrap($b);
}

wrap(items());
wrap([1, "a"]);
