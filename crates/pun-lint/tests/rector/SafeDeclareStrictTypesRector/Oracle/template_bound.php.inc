<?php

namespace Pun\Oracle\SafeStrict;

/**
 * @template T of array<mixed>
 * @param T $value
 */
function wrap(array $value): void
{
}

function items(): array
{
    return [];
}

wrap(items());
-----
<?php

declare(strict_types=1);

namespace Pun\Oracle\SafeStrict;

/**
 * @template T of array<mixed>
 * @param T $value
 */
function wrap(array $value): void
{
}

function items(): array
{
    return [];
}

wrap(items());
