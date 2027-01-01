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

final class Leaf extends Base
{
    public int $leaf = 1;
}

final class Twig
{
    public int $twig = 1;
}

/** @phpstan-sealed SealedLeaf */
class Sealed
{
}

final class SealedLeaf extends Sealed
{
}

// a comparison that does not hold takes nothing out of the object
function plain(Base $a, Base $b, Sealed $c): bool
{
    if ($a::class === Leaf::class) {
        dumpType($a);
        return true;
    }
    dumpType($a);
    if (get_class($b) !== Leaf::class) {
        dumpType($b);
    }
    if ($c::class !== SealedLeaf::class) {
        dumpType($c);
    }

    return $a instanceof Leaf;
}

// the members of a union are all handled
function exhausted(Leaf|Twig $a): int
{
    return match (true) {
        $a::class === Leaf::class => $a->leaf,
        $a::class === Twig::class => $a->twig,
    };
}
