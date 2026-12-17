<?php

declare(strict_types=1);

namespace RememberedCallInArray;

function schemePort(string $url): ?int
{
    $parts = parse_url($url);
    $scheme = $parts['scheme'] ?? '';

    if (!in_array(strtolower($scheme), ['http', 'https'], true)) {
        return null;
    }

    return strtolower($scheme) === 'https' ? 443 : 80;
}

function trimmed(string $value): string
{
    if (!in_array(trim($value), ['a', 'b'], true)) {
        \PHPStan\dumpType(trim($value));

        return '';
    }
    \PHPStan\dumpType(trim($value));

    return trim($value) === 'b' ? 'B' : 'A';
}

function single(string $value): string
{
    if (trim($value) !== 'a') {
        return '';
    }
    \PHPStan\dumpType(trim($value));

    return $value;
}

function variable(string $value): string
{
    $trimmed = trim($value);
    if (!in_array($trimmed, ['a', 'b'], true)) {
        return '';
    }
    \PHPStan\dumpType($trimmed);

    return $trimmed;
}
