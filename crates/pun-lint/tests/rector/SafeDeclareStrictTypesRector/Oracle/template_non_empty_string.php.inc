<?php

namespace Pun\Oracle\SafeStrict;

/**
 * @template T
 * @param T $value
 */
function wrap(mixed $value): void
{
}

function greet(string $name): void
{
    wrap("Hello " . $name);
}
