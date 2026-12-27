<?php

declare(strict_types=1);

namespace IsAAllowString;

class Foo {}
class Bar extends Foo {}
final class Baz {}

/**
 * @return list<bool>
 */
function f(string $class, object $object, Bar $bar, Baz $baz, bool $allow): array
{
    return [
        is_a(Bar::class, Foo::class),
        is_a(Bar::class, Foo::class, true),
        is_a($class, Foo::class),
        is_a($class, Foo::class, false),
        is_a($class, Foo::class, true),
        is_a($object, Foo::class),
        is_a($bar, Foo::class),
        is_a($baz, Foo::class),
        is_a(Bar::class, Foo::class, $allow),
        is_a(Foo::class, Bar::class, true),
        is_subclass_of($class, Foo::class),
        is_subclass_of($class, Foo::class, false),
    ];
}
