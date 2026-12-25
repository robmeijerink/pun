<?php

declare(strict_types=1);

namespace ClassStringOffsets;

// #388: `class-string<Parent>` may be the subclass a constant array is keyed by

abstract class State
{
    private const array NEXT = [Draft::class => 'published'];

    private const array EVENTS = [Draft::class => ['publish' => 'published']];

    public function late(): ?string
    {
        return self::NEXT[static::class] ?? null;
    }

    public function nested(string $event): ?string
    {
        return self::EVENTS[static::class][$event] ?? null;
    }

    public function inIsset(): bool
    {
        return isset(self::NEXT[static::class]);
    }

    public function nestedIsset(): bool
    {
        return isset(self::EVENTS[static::class]['publish']);
    }

    public function inEmpty(): bool
    {
        return empty(self::EVENTS[static::class]);
    }

    /** @param class-string<State> $class */
    public function parameter(string $class): ?string
    {
        return self::NEXT[$class] ?? null;
    }

    /**
     * @template T of State
     * @param class-string<T> $class
     */
    public function template(string $class): ?string
    {
        return self::NEXT[$class] ?? null;
    }

    /** @param class-string $class */
    public function anyClass(string $class): ?string
    {
        return self::NEXT[$class] ?? null;
    }

    /** @param class-string<Other> $class */
    public function unrelated(string $class): ?string
    {
        return self::NEXT[$class] ?? null;
    }

    /** @param class-string<Other> $class */
    public function unrelatedIsset(string $class): bool
    {
        return isset(self::NEXT[$class]);
    }

    /** @param class-string<Other> $class */
    public function unrelatedEmpty(string $class): bool
    {
        return empty(self::NEXT[$class]);
    }

    /** @param class-string<Other> $class */
    public function unrelatedNested(string $class, string $event): ?string
    {
        return self::EVENTS[$class][$event] ?? null;
    }

    public function otherLiteral(): ?string
    {
        return self::NEXT[Other::class] ?? null;
    }

    public function sameLiteral(): string
    {
        return self::NEXT[Draft::class] ?? 'none';
    }

    /**
     * @param array{ClassStringOffsets\Draft: string} $names
     * @param class-string<State> $class
     */
    public function assign(array $names, string $class): string
    {
        $names[$class] ??= 'none';

        return $names[$class];
    }
}

final class Draft extends State
{
    public function own(): ?string
    {
        return ['ClassStringOffsets\Draft' => 'x'][self::class] ?? null;
    }
}

final class Other
{
}
