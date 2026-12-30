<?php

namespace ArrayCastMixed;

function text(string $value): void
{
}

function native(mixed $value): void
{
    text((array) $value);
}

/** @param mixed $value */
function documented($value): void
{
    text((array) $value);
}

function untyped($value): void
{
    text((array) $value);
}

/** A leading backslash reflects a conversion function natively, which takes a mixed value. */
function converted(mixed $one): void
{
    $a = array_map('\strval', (array) $one);
    $b = array_map('\intval', (array) $one);
    $c = array_map('strval', (array) $one);
    $d = array_map('\strtolower', (array) $one);
}

/** A closure that declares `array` is that array, not the `array<mixed, mixed>` of its body. */
function closureReturn(mixed $value): void
{
    $declared = fn (): array => (array) $value;
    text($declared());
    $inferred = fn () => (array) $value;
    text($inferred());
}
