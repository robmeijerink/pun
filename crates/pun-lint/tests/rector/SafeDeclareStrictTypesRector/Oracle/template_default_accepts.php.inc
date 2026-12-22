<?php

namespace Pun\Oracle\SafeStrict;

/**
 * @template T
 * @param T $first
 * @param T $second
 */
function wrap(mixed $first, string|int $second = PHP_INT_SIZE): void
{
}

wrap("a");
-----
<?php

declare(strict_types=1);

namespace Pun\Oracle\SafeStrict;

/**
 * @template T
 * @param T $first
 * @param T $second
 */
function wrap(mixed $first, string|int $second = PHP_INT_SIZE): void
{
}

wrap("a");
