<?php

declare(strict_types=1);

namespace ClosureUnionTemplates;

use Closure;

class Fruit {}

final class Apple extends Fruit
{
    public string $name = 'apple';
}

final class Pear extends Fruit {}

/**
 * @template TRow of Fruit
 */
trait Answers
{
    /**
     * @template TPicked of TRow
     *
     * @param  (Closure(TPicked, int): (array<string, mixed>|null))|(Closure(TRow, int): (array<string, mixed>|null))  $answer
     */
    public static function fake(Closure $answer): void {}
}

final class Judge
{
    /** @use Answers<Apple|Pear> */
    use Answers;
}

Judge::fake(static fn (Apple $apple): array => ['name' => $apple->name]);
Judge::fake(static fn (Fruit $fruit): array => []);

/**
 * @template TPicked of Fruit
 *
 * @param  (Closure(TPicked, int): (array<string, mixed>|null))|(Closure(Pear, int): (array<string, mixed>|null))  $answer
 */
function pick(Closure $answer): void {}

pick(static fn (Apple $apple): array => ['name' => $apple->name]);
pick(static fn (Apple $apple): int => 1);

/**
 * @template TPicked of Fruit
 *
 * @param  (Closure(TPicked $fruit, int $index): (array<string, mixed>|null))|(Closure(Pear $fruit, int $index): (array<string, mixed>|null))  $answer
 */
function named(Closure $answer): void {}

named(static fn (Apple $apple): array => ['name' => $apple->name]);

/**
 * @param  (Closure(Fruit): mixed)|(Closure(Pear): mixed)  $plain
 */
function plain(Closure $plain): void {}

plain(static fn (Apple $apple): string => $apple->name);
