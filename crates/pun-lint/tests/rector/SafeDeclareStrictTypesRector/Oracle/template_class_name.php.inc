<?php

namespace Pun\Oracle\SafeStrict;

/**
 * @template T
 * @param T $value
 */
function wrap(mixed $value): void
{
}

wrap(\stdClass::class);
