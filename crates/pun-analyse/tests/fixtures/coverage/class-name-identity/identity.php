<?php

declare(strict_types=1);

namespace Cni;

use function PHPStan\dumpType;

class Base
{
    public function run(): void
    {
        dumpType(self::class === Base::class);
        dumpType(self::class === Other::class);
        dumpType('Cni\Base' === Base::class);
        dumpType(Base::class === Base::class);
        dumpType(self::class !== Base::class);
        dumpType(static::class === Base::class);
        if (self::class === Base::class) {
            echo 'same';
        }
    }
}

class Other
{
}
