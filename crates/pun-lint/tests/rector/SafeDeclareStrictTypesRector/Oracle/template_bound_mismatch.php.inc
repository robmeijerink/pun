<?php

namespace Pun\Oracle\SafeStrict;

/**
 * @template T of int
 * @param T $value
 */
function wrap(int $value): void
{
}

function text(): string
{
    return "1";
}

wrap(text());
