<?php

declare(strict_types=1);

namespace ArrayMapArrays;

use function PHPStan\dumpType;

final class MultiArrayMap
{
    /** @return list<string> */
    public function pairs(): array
    {
        $byKey = ['a' => 'x', 'b' => 'y'];

        return array_map(fn (string $value, string $key): string => $key.$value, $byKey, array_keys($byKey));
    }

    /** @return list<string> */
    public function single(): array
    {
        $byKey = ['a' => 'x', 'b' => 'y'];

        return array_map(fn (string $value): string => $value, $byKey);
    }

    /**
     * @param array<string, string> $map
     * @param array<int, string> $sparse
     * @param non-empty-array<string, int> $nonEmpty
     */
    public function types(array $map, array $sparse, array $nonEmpty): void
    {
        dumpType(array_map(fn ($v) => $v, ['a' => 'x', 'b' => 'y']));
        dumpType(array_map(fn ($v, $k) => $k.$v, ['a' => 'x', 'b' => 'y'], array_keys(['a' => 'x', 'b' => 'y'])));
        dumpType(array_map(fn ($v, $w) => $v.$w, $map, $map));
        dumpType(array_map(fn ($v, $w) => $v.$w, $sparse, $sparse));
        dumpType(array_map(fn ($a, $b, $c) => 1, $map, $map, $map));
        dumpType(array_map(fn (int $v, string $w): string => $w, $nonEmpty, $map));
        dumpType(array_map(null, $map, $map));
        dumpType(array_map(null, $map, $sparse));
        dumpType(array_map(null, ['a' => 1, 'b' => 2], [3, 4]));
        dumpType(array_map(null, ['a' => 1], [2, 3]));
        dumpType(array_map(null, $map));
        dumpType(array_map(fn ($v) => $v, $map));
        dumpType(array_map(fn ($v) => $v, $sparse));
    }
}
