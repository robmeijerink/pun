<?php

namespace Pun\Oracle\SafeStrict;

/** @template T */
final class Box
{
    /** @param T $value */
    public function __construct(mixed $value)
    {
    }
}

/** @return array{int, int} */
function pair(): array
{
    return [1, 2];
}

new Box(pair());
