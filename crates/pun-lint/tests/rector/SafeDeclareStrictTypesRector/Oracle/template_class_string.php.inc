<?php

namespace Pun\Oracle\SafeStrict;

/**
 * @template T
 * @param T $value
 */
function wrap(mixed $value): void
{
}

/** @return class-string */
function name(): string
{
    return "stdClass";
}

wrap(name());
