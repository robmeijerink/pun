<?php

namespace Pun\Oracle\SafeStrict;

/**
 * @template T
 * @param T $value
 */
function wrap(mixed $value): void
{
}

wrap(new class (1) {
    public function __construct(int $a)
    {
    }
});
