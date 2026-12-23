<?php

declare(strict_types=1);

namespace GenericAliases;

interface Item {}

final class Book implements Item {}

final class Tag {}

/**
 * @phpstan-type Types<TItem of Item, TName of string> class-string<TItem>|TName|array<int, class-string<TItem>|TName>
 * @phpstan-type Single<T> array{value: T}
 * @phpstan-type Numbers<N of int|string> list<N>
 * @phpstan-type PairWithDefault<A, B = A> array{A, B}
 * @phpstan-type Bounded<A of int|string, B of A> array{A, B}
 * @phpstan-type AllDefaults<A = int, B = A> array{A, B}
 * @phpstan-type Nested<T> list<Single<T>>
 * @phpstan-type Plain list<int>
 */
final class Finder
{
    /**
     * @template TItem of Item
     * @template TName of string
     * @param Types<TItem, TName> $types
     * @return TItem
     */
    public function among(string|array $types): Item
    {
        throw new \RuntimeException();
    }

    /**
     * @param Single<Single<int>> $nested
     * @param PairWithDefault<int> $pair
     * @param AllDefaults $defaults
     * @param Nested<string> $list
     * @param Plain $plain
     */
    public function valid(array $nested, array $pair, array $defaults, array $list, array $plain): void
    {
        \PHPStan\dumpType($nested);
        \PHPStan\dumpType($pair);
        \PHPStan\dumpType($defaults);
        \PHPStan\dumpType($list);
        \PHPStan\dumpType($plain);
    }

    /**
     * @param Single<int, string> $tooMany
     * @param Single $bare
     * @param PairWithDefault $tooFew
     * @param Numbers<Book> $outsideBound
     * @param Bounded<int, string> $outsideDependentBound
     */
    public function invalid(array $tooMany, array $bare, array $tooFew, array $outsideBound, array $outsideDependentBound): void
    {
    }

    /**
     * @template T
     * @param Single<T> $box
     * @return T
     */
    public function unbox(array $box)
    {
        return $box['value'];
    }

    /** @return Single<int> */
    public function wrong(): array
    {
        return ['value' => 'a'];
    }
}

/**
 * @phpstan-import-type Single from Finder
 * @phpstan-import-type Numbers from Finder as Imported
 */
final class Importer
{
    /**
     * @param Single<bool> $single
     * @param Imported<int> $numbers
     */
    public function run(array $single, array $numbers): void
    {
        \PHPStan\dumpType($single);
        \PHPStan\dumpType($numbers);
    }
}

/**
 * @template T
 * @phpstan-type Shadows<T> array{T}
 * @phpstan-type WithClass<U> array{T, U}
 */
final class Holder
{
    /** @param WithClass<int> $pair */
    public function pair(array $pair): void
    {
        \PHPStan\dumpType($pair);
    }
}

/**
 * @phpstan-type Unclosed<T array{T}
 * @phpstan-type Missing<> int
 * @phpstan-type NoBody<T>
 */
final class Malformed {}

function find(Finder $finder, Importer $importer, string $class): void
{
    \PHPStan\dumpType($finder->among([Book::class]));
    $finder->among([$class]);
    $finder->among([1]);
    \PHPStan\dumpType($finder->unbox(['value' => 1.5]));
    $finder->invalid([1], [2], [3], [4], [5]);
    $importer->run(['value' => 1], [1]);
    $importer->run(['value' => true], ['a']);
}
