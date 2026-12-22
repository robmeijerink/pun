<?php

namespace Pun\Oracle\SafeStrict;

/**
 * @template T of array<mixed>
 * @param T $value
 */
function wrap(array $value): void
{
}

/** @return array{int, int} */
function pair(): array
{
    return [1, 2];
}

wrap(pair());
