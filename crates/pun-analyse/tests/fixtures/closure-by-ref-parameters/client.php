<?php

declare(strict_types=1);

namespace ClosureByRefParameters;

final class Client
{
    /**
     * @param \Closure(string, ?array<string, mixed>&=): bool $send
     * @param \Closure(string, ?array<string, mixed>&): bool $sendRequired
     * @param \Closure(string, ?array<string, mixed>): bool $sendByValue
     */
    public function __construct(
        private readonly \Closure $send,
        private readonly \Closure $sendRequired,
        private readonly \Closure $sendByValue,
    ) {}

    /**
     * @param array<string, mixed>|null $failure
     */
    public function call(string $body, ?array &$failure = null): bool
    {
        $failure = null;

        return ($this->send)($body, $failure);
    }

    /**
     * @param array<string, mixed>|null $failure
     */
    public function required(string $body, ?array &$failure = null): bool
    {
        $failure = null;

        return ($this->sendRequired)($body, $failure);
    }

    /**
     * @param array<string, mixed>|null $failure
     */
    public function byValue(string $body, ?array &$failure = null): bool
    {
        $failure = null;

        return ($this->sendByValue)($body, $failure);
    }
}

/**
 * @param \Closure(int&, string): void $first
 * @param \Closure(\Countable&\Stringable): int $intersection
 */
function others(\Closure $first, \Closure $intersection, \Countable&\Stringable $item): int
{
    $first($a, 'x');

    return $intersection($item);
}
