<?php

declare(strict_types=1);

namespace PregReplaceNullableSubjects;

use function PHPStan\dumpType;

function collapse(string $text): string
{
    $text = preg_replace('/\s+/', ' ', $text);
    dumpType($text);
    dumpType(preg_replace('/,/', ';', $text));

    return (string) preg_replace('/,/', ';', $text);
}

function collapseTwice(string $text): string
{
    $text = preg_replace('/\s+/', ' ', $text);

    return preg_replace('/,/', ';', $text);
}

/**
 * @param array<string, string> $strings
 * @param array<string, string>|string $either
 */
function subjects(?string $nullable, int|string|null $scalar, array $strings, array|string $either, mixed $mixed): void
{
    dumpType(preg_replace_callback('/a/', static fn (array $m): string => 'b', $nullable));
    dumpType(preg_replace('/a/', 'b', $scalar));
    // an array subject keeps the array overload
    dumpType(preg_replace('/a/', 'b', $either));
    dumpType(str_replace('a', 'b', $nullable));
}
