<?php

namespace Pun\Oracle\SafeStrict;

final class MixinMethods
{
    public function toBe(mixed $expected): void
    {
    }
}

/**
 * @mixin MixinMethods
 */
final class MixinHolder
{
    public function __construct()
    {
    }

    public function __call(string $name, array $arguments): mixed
    {
        return null;
    }
}

(new MixinHolder())->toBe(1);
-----
<?php

declare(strict_types=1);

namespace Pun\Oracle\SafeStrict;

final class MixinMethods
{
    public function toBe(mixed $expected): void
    {
    }
}

/**
 * @mixin MixinMethods
 */
final class MixinHolder
{
    public function __construct()
    {
    }

    public function __call(string $name, array $arguments): mixed
    {
        return null;
    }
}

(new MixinHolder())->toBe(1);
