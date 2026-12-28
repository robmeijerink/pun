<?php

declare(strict_types=1);

namespace StaticDynamicMethodNames;

final class Foo
{
    public function doFoo(int $n = 0): void
    {
    }

    public static function doQux(string $s = 'default'): void
    {
    }

    public function run(bool $flag): void
    {
        $static = 'doQux';
        $instance = 'doFoo';
        $either = $flag ? 'doFoo' : 'doQux';
        $missing = 'nope';
        self::$static(1);
        self::$instance('x');
        self::$either(1);
        self::$missing();
        self::$static('ok');
        self::{'doQux'}(2);
    }
}
