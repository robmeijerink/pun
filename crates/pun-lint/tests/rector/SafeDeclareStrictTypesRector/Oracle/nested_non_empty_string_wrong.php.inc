<?php

namespace Pun\Oracle\SafeStrict;

/** @param array{non-empty-string} $value */
function wrap(array $value): void
{
}

function greet(string $name): void
{
    wrap([$name]);
}
