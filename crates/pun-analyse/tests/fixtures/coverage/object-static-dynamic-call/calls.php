<?php

declare(strict_types=1);

namespace ObjectStaticDynamicCall;

final class Foo
{
    public function doFoo(int $n = 0): void {}

    public static function doQux(string $s = 'default'): void {}
}

function f(Foo $foo, bool $flag): void
{
    $static = 'doQux';
    $instance = 'doFoo';
    $missing = 'nope';
    $either = $flag ? 'doQux' : 'nope';
    $foo::$static(1);
    $foo::$instance('x');
    $foo::$missing();
    $foo::$static('ok');
    $foo::$either(2);
    $foo::doFoo('x');
    $foo::doQux(3);
    (new Foo())::$static(4);
    ($foo)::$instance('y');
    (($foo))::$missing();
}
