<?php

namespace PunFacadeRoots;

use Illuminate\Support\Facades\Facade;

use function PHPStan\Testing\assertType;

final class Badge {}

class BadgeRegistry
{
    public function find(string $name): ?Badge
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

/** @method string tagged() */
final class TaggedRegistry
{
    public function __call(string $name, mixed $arguments): string
    {
        return $name;
    }
}

final class Badges extends Facade
{
    protected static function getFacadeAccessor(): string
    {
        return BadgeRegistry::class;
    }
}

/** @method static string find(int $id) */
final class Documented extends Facade
{
    protected static function getFacadeAccessor(): string
    {
        return BadgeRegistry::class;
    }
}

/** @mixin BadgeRegistry */
final class MixedIn extends Facade
{
    protected static function getFacadeAccessor(): string
    {
        return 'pun.unknown';
    }
}

final class Aliased extends Facade
{
    protected static function getFacadeAccessor(): string
    {
        return 'cache';
    }
}

final class Bound extends Facade
{
    protected static function getFacadeAccessor(): string
    {
        return \Illuminate\Contracts\Events\Dispatcher::class;
    }
}

class BaseBadges extends Facade
{
    protected static function getFacadeAccessor(): string
    {
        return BadgeRegistry::class;
    }
}

final class Inherited extends BaseBadges {}

final class TaggedRoot extends Facade
{
    protected static function getFacadeAccessor(): string
    {
        return TaggedRegistry::class;
    }
}

class Calls
{
    public function roots(): void
    {
        assertType('PunFacadeRoots\Badge|null', Badges::find('gold'));
        assertType('list<1>', Badges::wrap(1));
        assertType('PunFacadeRoots\Badges', Badges::fluent());
        assertType('PunFacadeRoots\BadgeRegistry', Badges::make());
        assertType('PunFacadeRoots\Badge|null', Inherited::find('gold'));
        assertType('string', Aliased::getDefaultDriver());
        assertType('bool', Bound::hasListeners('event'));
    }

    public function tags(): void
    {
        assertType('string', Documented::find(1));
        assertType('int', Documented::reveal());
        assertType('PunFacadeRoots\Badge|null', MixedIn::find('gold'));
    }

    public function hidden(): void
    {
        assertType('int', Badges::guarded());
        assertType('int', Badges::hidden());
        assertType('int', MixedIn::guarded());
    }

    public function errors(): void
    {
        $found = Badges::find(1);
        $found = Badges::find();
        Badges::missing();
        Inherited::missing();
        Aliased::missing();
        TaggedRoot::tagged();
    }
}
