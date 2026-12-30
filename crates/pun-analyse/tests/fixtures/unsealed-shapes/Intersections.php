<?php declare(strict_types=1);

/** @param array{bar: string, ...} $a */
function unsealed(array $a): void {}

/** @param array{bar: string} $a */
function sealed(array $a): void {}

/** @param array{bar?: string, ...} $a */
function optional(array $a): void {}

/** @param array{bar: string, ...<string, int>} $a */
function typed(array $a): void {}

/** @param array<mixed> $array */
function assigned(array $array): void
{
    $array['bar'] = 'string';
    unsealed($array);
}

/** @param array<mixed> $array */
function narrowed(array $array): void
{
    if (isset($array['bar']) && is_string($array['bar'])) {
        unsealed($array);
    }
}

/** @param array<mixed> $array */
function wrongValue(array $array): void
{
    $array['bar'] = 1;
    unsealed($array);
}

/** @param array<mixed> $array */
function missingKey(array $array): void
{
    $array['baz'] = 'x';
    unsealed($array);
}

/** @param array<string> $array */
function hasOffsetOnly(array $array): void
{
    if (array_key_exists('bar', $array)) {
        unsealed($array);
    }
}

/** @param array<mixed> $array */
function optionalKey(array $array): void
{
    $array['bar'] = 'string';
    optional($array);
}

/** @param array<mixed> $array */
function optionalMissing(array $array): void
{
    optional($array);
}

/** @param array<mixed> $array */
function sealedCase(array $array): void
{
    $array['bar'] = 'string';
    sealed($array);
}

/** @param array<string, int> $array */
function typedOk(array $array): void
{
    $array['bar'] = 'string';
    typed($array);
}

/** @param array<int, int> $array */
function typedWrongKey(array $array): void
{
    $array['bar'] = 'string';
    typed($array);
}

/** @param array<string, string> $array */
function typedWrongValue(array $array): void
{
    $array['bar'] = 'string';
    typed($array);
}

/** @param array{a?: int, ...<string, int>} $a */
function typedOptional(array $a): void {}

/** @param array{a?: int, b?: string} $array */
function nonEmptyShape(array $array): void
{
    if ($array !== []) {
        typedOptional($array);
    }
}

/** @param array<int> $array */
function hasOffsetWrongValue(array $array): void
{
    if (array_key_exists('bar', $array)) {
        unsealed($array);
    }
}
