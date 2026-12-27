<?php

declare(strict_types=1);

namespace GetClassWithoutArgument;

use function PHPStan\dumpType;

trait Named
{
    public function inTrait(): int
    {
        return get_class();
    }
}

class Base
{
    use Named;

    public function run(): void
    {
        dumpType(get_class());
        dumpType(get_class($this));
        $closure = function (): void {
            dumpType(get_class());
        };
    }
}

final class Sealed
{
    public function run(): void
    {
        dumpType(get_class());
    }
}

class Child extends Base
{
    public function child(): void
    {
        dumpType(get_class());
    }
}
