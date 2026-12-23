<?php

declare(strict_types=1);

interface Item {}

final class Book implements Item {}

/**
 * @phpstan-type Types<TItem of Item, TName of string> class-string<TItem>|TName|array<int, class-string<TItem>|TName>
 */
final class Finder
{
    /**
     * @template TItem of Item
     * @template TName of string
     * @param Types<TItem, TName> $types
     */
    public function among(string|array $types): void {}
}

function find(Finder $finder, string $class): void
{
    $finder->among([Book::class]);
    $finder->among([$class]);
}
