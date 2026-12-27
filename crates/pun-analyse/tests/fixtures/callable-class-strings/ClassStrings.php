<?php declare(strict_types=1);

class Two
{
    public static function isType(): bool { return true; }
    public function instance(): bool { return true; }
    private static function priv(): bool { return true; }
    protected static function prot(): bool { return true; }
    public static function usePriv(): bool { return self::priv(); }
}

final class Three
{
    public static function s3(): void {}
}

class Magic
{
    /** @param array<mixed> $a */
    public static function __callStatic(string $n, array $a): mixed { return null; }
}

class Base
{
    public static function staticFunc(): void {}

    public function run(): void
    {
        call_user_func([static::class, 'staticFunc']);
        call_user_func([static::class, 'nope']);
    }
}

final class FinalBase
{
    public static function staticFunc(): void {}

    public function run(): void
    {
        call_user_func([static::class, 'staticFunc']);
        call_user_func([static::class, 'nope']);
        call_user_func([self::class, 'staticFunc']);
    }
}

/**
 * @param class-string<Two> $two
 * @param class-string $any
 * @param class-string<Magic> $magic
 * @param class-string<Two>|class-string<Three> $u
 * @param class-string<Three> $three
 */
function check(string $two, string $any, string $magic, string $u, string $three): void
{
    call_user_func([$two, 'isType']);
    call_user_func([$two, 'instance']);
    call_user_func([$two, 'missing']);
    call_user_func([$two, 'priv']);
    call_user_func([$two, 'prot']);
    call_user_func([$any, 'whatever']);
    call_user_func([$magic, 'anything']);
    call_user_func([$u, 'isType']);
    call_user_func([$u, 's3']);
    call_user_func([$three, 's3']);
    call_user_func([$three, 'missing']);
}
