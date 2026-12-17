<?php

declare(strict_types=1);

namespace ParamNativeUnion;

final class Decoder
{
    /**
     * @param array<int|string, mixed>|string|null $data
     * @return array<int|string, mixed>|null
     */
    public function decode(array|string|null $data): array|string|null
    {
        return is_string($data) ? html_entity_decode($data) : $data;
    }
}

function plainText(Decoder $decoder, string $raw): string
{
    $decoded = $decoder->decode($raw);
    \PHPStan\dumpType($decoded);

    return is_string($decoded) ? $decoded : '';
}

/**
 * @param array<string, string> $record
 */
function recordId(array|string|int $record): string
{
    \PHPStan\dumpType($record);
    if (is_array($record)) {
        return $record['id'] ?? '';
    }

    return (string) $record;
}

/**
 * @param int $value
 */
function scalar(int|string $value): string
{
    \PHPStan\dumpType($value);

    return (string) $value;
}

/**
 * @param int $value
 */
function nullable(?int $value): int
{
    \PHPStan\dumpType($value);

    return $value ?? 0;
}

/**
 * @param positive-int|non-empty-string $value
 */
function described(int|string $value): string
{
    \PHPStan\dumpType($value);

    return (string) $value;
}

function callers(): string
{
    return recordId('id') . recordId(1) . scalar('a') . described(1);
}
