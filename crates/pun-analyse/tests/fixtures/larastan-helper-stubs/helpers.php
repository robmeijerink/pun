<?php

// Laravel's own declarations, which Larastan's stubs/common/Helpers.stub replaces

/**
 * @phpstan-assert-if-true !=null|'' $value
 * @phpstan-assert-if-false !=numeric|bool $value
 */
function filled(mixed $value): bool
{
    return $value !== null && $value !== '';
}

/**
 * @phpstan-assert-if-false !=null|'' $value
 * @phpstan-assert-if-true !=numeric|bool $value
 */
function blank(mixed $value): bool
{
    return $value === null || $value === '';
}
