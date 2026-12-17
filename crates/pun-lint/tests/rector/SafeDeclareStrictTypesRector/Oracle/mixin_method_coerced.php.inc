<?php

namespace Pun\Oracle\SafeStrict;

final class MixinCoercedMethods
{
    public function toBe(int $expected): void
    {
    }
}

/**
 * @mixin MixinCoercedMethods
 */
final class MixinCoercedHolder
{
    public function __construct()
    {
    }

    public function __call(string $name, array $arguments): mixed
    {
        return null;
    }
}

(new MixinCoercedHolder())->toBe("1");
