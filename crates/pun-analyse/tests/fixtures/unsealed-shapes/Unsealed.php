<?php

declare(strict_types=1);

/** @param array{timeout?: int|float, headers?: array<array-key, string>, ...} $options */
function send(array $options): void
{
}

/** @param array{timeout?: int, ...<string, int>} $limits */
function limit(array $limits): void
{
}

/**
 * @param array<string, mixed> $options
 * @param array<string, mixed> $job
 * @param array<string, string> $names
 * @param array<int, int> $byId
 */
function caller(array $options, array $job, array $names, array $byId): void
{
    send($options);
    send(['timeout' => 3, 'headers' => ['X-Token' => $job['token']]]);
    send(['timeout' => 'slow']);
    limit($options);
    limit(['timeout' => 3, 'retries' => 2]);
    limit(['timeout' => 3, 'mode' => 'fast']);
    limit($names);
    limit($byId);
}
