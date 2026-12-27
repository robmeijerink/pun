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
