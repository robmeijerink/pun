<?php

namespace Pun\Oracle\SafeStrict;

/**
 * @template T
 * @param T $value
 */
function wrap(mixed $value): void
{
}

function reindex(array $items): void
{
    wrap(array_values($items));
}
