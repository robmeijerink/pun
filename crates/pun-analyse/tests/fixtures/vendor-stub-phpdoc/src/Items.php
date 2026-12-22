<?php

declare(strict_types=1);

namespace App;

final class Items
{
    /**
     * @param string|array<int> $either
     */
    public function narrow(mixed $item, string|array $either, string $name): void
    {
        if (array_is_list($item)) {
            \PHPStan\dumpType($item);
        } else {
            \PHPStan\dumpType($item);
        }

        \PHPStan\dumpType(array_is_list($item) ? $item : [$item]);

        if (array_is_list($either)) {
            \PHPStan\dumpType($either);
        }

        if (str_starts_with($name, 'a')) {
            \PHPStan\dumpType($name);
        }

        echo str_contains(null, 'a') ? 'a' : 'b';
    }
}
