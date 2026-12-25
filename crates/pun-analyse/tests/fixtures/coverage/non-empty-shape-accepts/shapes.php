<?php

declare(strict_types=1);

// #388: a shape narrowed to a non-empty one keeps the value type of each key

/** @return array{a?: int, b?: string}|null */
function filtered(int $a, string $b): ?array
{
    $filtered = array_filter(['a' => $a, 'b' => $b]);

    return $filtered === [] ? null : $filtered;
}

/**
 * @param non-empty-array{a?: int, b?: string} $shape
 * @return array{a?: int, b?: string}
 */
function sameKeys(array $shape): array
{
    return $shape;
}

/**
 * @param non-empty-array{a?: int, b?: string} $shape
 * @return non-empty-array{a?: int, b?: string}
 */
function nonEmpty(array $shape): array
{
    return $shape;
}

/**
 * @param non-empty-array{a?: int, b?: string} $shape
 * @return array{a?: int, b?: int}
 */
function wrongValue(array $shape): array
{
    return $shape;
}

/**
 * @param non-empty-array{a?: int, b?: string} $shape
 * @return array{a?: int, b: string}
 */
function requiredKey(array $shape): array
{
    return $shape;
}

/**
 * @param non-empty-array{a?: int, b?: string} $shape
 * @return array{a?: int, b?: string, c: string}
 */
function missingKey(array $shape): array
{
    return $shape;
}

/**
 * @param non-empty-array{a?: int, b?: string} $shape
 * @return array{a?: int, b?: string, c?: float}
 */
function missingOptionalKey(array $shape): array
{
    return $shape;
}

/**
 * @param non-empty-array{a?: int, b?: string} $shape
 * @return array{a?: int}
 */
function extraKey(array $shape): array
{
    return $shape;
}

/**
 * @param array{a?: int, b?: string, ...<string, float>} $shape
 * @return array{a?: int, b?: string, c?: float}
 */
function unsealedInput(array $shape): array
{
    if ($shape === []) {
        return [];
    }

    return $shape;
}

/**
 * @param array{a?: int, b?: string, ...<string, float>} $shape
 * @return array{a?: int, b?: string, c?: int}
 */
function unsealedInputWrongValue(array $shape): array
{
    if ($shape === []) {
        return [];
    }

    return $shape;
}

/**
 * @param non-empty-array{a?: int, b?: string} $shape
 * @return array{a?: int, b?: string, ...}
 */
function unsealedReturn(array $shape): array
{
    return $shape;
}

/** @param array{a?: int, b?: string} $shape */
function takesShape(array $shape): void
{
}

/** @param array{a?: int, b?: bool} $shape */
function takesOther(array $shape): void
{
}

/** @param array{a?: int, b?: string} $shape */
function argument(array $shape): void
{
    if ($shape !== []) {
        takesShape($shape);
        takesOther($shape);
    }
}

/**
 * @param array{a?: int, b?: string|null} $shape
 * @return array{a?: int, b: string}
 */
function narrowedKey(array $shape): array
{
    if ($shape === [] || ! isset($shape['b'])) {
        return ['b' => ''];
    }

    return $shape;
}

/**
 * @param array{a: int, ...<string, float>} $shape
 * @return array{a: int, c: float}
 */
function unsealedMaybeKey(array $shape): array
{
    return $shape;
}

/**
 * @param array<string, int> $values
 * @return array{a?: string}
 */
function generalArray(array $values): array
{
    return $values;
}
