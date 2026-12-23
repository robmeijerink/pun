<?php

namespace PunUnknownFacadeRoots;

use Illuminate\Support\Facades\Facade;

use function PHPStan\Testing\assertType;

class BadgeRegistry
{
    public function find(string $name): ?\stdClass
    {
        return null;
    }

    /**
     * @template T
     * @param T $value
     * @return list<T>
     */
    public function wrap(mixed $value): array
    {
        return [$value];
    }

    public function fluent(): static
    {
        return $this;
    }

    public static function make(): self
    {
        return new self();
    }

    protected function guarded(): int
    {
        return 1;
    }

    private function hidden(): int
    {
        return $this->guarded();
    }

    public function reveal(): int
    {
        return $this->hidden();
    }
}

/** What the container can't build: an int it can't guess. */
final class Unbuildable
{
    public function __construct(public int $size) {}

    public function size(): int
    {
        return $this->size;
    }
}

interface Contract
{
    public function describe(): string;
}

final class UnknownAlias extends Facade
{
    protected static function getFacadeAccessor(): string
    {
        return 'pun.unknown';
    }
}

final class Unbound extends Facade
{
    protected static function getFacadeAccessor(): string
    {
        return Contract::class;
    }
}

final class Computed extends Facade
{
    protected static function getFacadeAccessor(): string
    {
        $class = BadgeRegistry::class;

        return $class;
    }
}

final class Failing extends Facade
{
    protected static function getFacadeAccessor(): string
    {
        return Unbuildable::class;
    }
}

class Calls
{
    public function unbound(): void
    {
        assertType('*ERROR*', Unbound::describe());
        assertType('*ERROR*', Failing::size());
        assertType('*ERROR*', UnknownAlias::anything());
        assertType('*ERROR*', Computed::missing());
    }
}
