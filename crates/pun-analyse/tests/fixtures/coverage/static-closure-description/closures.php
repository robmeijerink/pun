<?php

declare(strict_types=1);

namespace StaticClosures;

/** @param \Closure(string): int $c */
function takesTyped(\Closure $c): void {}

function takesInt(int $i): void {}

/** @param list<int> $l */
function takesList(array $l): void {}

class Foo
{
    public function run(): void
    {
        \PHPStan\dumpType(static fn (int $x): int => $x);
        \PHPStan\dumpType(static function (string $s): string { return $s; });
        \PHPStan\dumpType(fn (int $x): int => $x);
        takesTyped(static fn (int $x): int => $x);
        takesInt(static fn (int $x): int => $x);
        takesList([static fn (int $x): int => $x]);
        \PHPStan\dumpType(static fn () => 1);
        \PHPStan\dumpType(self::make(...));
        \PHPStan\dumpType(\Closure::fromCallable([self::class, 'make']));
    }

    public static function make(): int { return 1; }
}

/**
 * @template TKey of array-key
 * @template TValue
 */
final class Items
{
    /**
     * @template TK of array-key
     * @template TV
     * @param callable(TValue, TKey): (Items<TK, TV>|array<TK, TV>) $callback
     * @return array<TK, TV>
     */
    public function flat(callable $callback): array { return []; }
}

/**
 * A closure expression is described precisely where the parameter names an invariant template.
 *
 * @param Items<int, int> $items
 * @param \Closure(int): int $documented
 */
function read(Items $items, \Closure $documented, mixed $value): void
{
    $items->flat(static fn (int $i) => $value);
    $items->flat(fn (int $i) => $value);
    $items->flat(static function (int $i) use ($value) { return $value; });
    $items->flat($documented);
    $items->flat(strrev(...));
}
