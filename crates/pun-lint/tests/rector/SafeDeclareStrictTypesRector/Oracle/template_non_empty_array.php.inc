<?php

namespace Pun\Oracle\SafeStrict;

/**
 * @template T
 * @param T $value
 */
function wrap(mixed $value): void
{
}

function grow(array $items): void
{
    wrap(array_merge($items, [1]));
}
