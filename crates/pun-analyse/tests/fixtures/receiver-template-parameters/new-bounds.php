<?php declare(strict_types = 1);

namespace NewBounds;

/** @template T of \Countable */
class CountableBox { public function __construct() {} }

/** @template T of int */
class IntBox { public function __construct() {} }

/** @template T of array-key */
class KeyBox { public function __construct() {} }

/** @template T of int|string */
class UnionBox { public function __construct() {} }

/** @template T */
class AnyBox { public function __construct() {} }

/** @template T of array-key */
class NoConstructor {}

/** @template T of array-key = int */
class Defaulted {}

/**
 * @template K of array-key
 * @template V
 */
class Pair
{
    /** @param V $v */
    public function __construct(public mixed $v) {}
}

/** @extends Pair<string, int> */
final class SubPair extends Pair {}

/**
 * @template TKey of array-key
 * @template T
 */
class Collection
{
    /** @param array<TKey, T> $items */
    public function __construct(public array $items = []) {}
}

/**
 * @template TKey of array-key
 * @template T
 */
class Untyped
{
    /** @param array<mixed> $items */
    public function __construct(public array $items = []) {}
}

final class Foo {}

/** @template T */
final class Id {}

/** @param Id<Foo> $id */
function load(Id $id): void {}

/** @param Untyped<int, int> $c */
function takes(Untyped $c): void {}

/** @param Collection<int, int> $c */
function takesCollection(Collection $c): void {}

final class Holder
{
    /** @var Id<Foo> */
    public Id $id;

    /** @var Collection<int, Foo> */
    public Collection $items;

    /** @var Id<Foo>|null */
    public static ?Id $shared = null;

    public function __construct()
    {
        $this->id = new Id();
        $this->items = new Collection();
        self::$shared = new Id();
    }
}

\PHPStan\dumpType(new CountableBox());
\PHPStan\dumpType(new IntBox());
\PHPStan\dumpType(new KeyBox());
\PHPStan\dumpType(new UnionBox());
\PHPStan\dumpType(new AnyBox());
\PHPStan\dumpType(new NoConstructor());
\PHPStan\dumpType(new Defaulted());
\PHPStan\dumpType(new Pair(1));
\PHPStan\dumpType(new SubPair(1));
\PHPStan\dumpType(new Collection());
\PHPStan\dumpType(new Untyped());

/** @param Id<mixed> $explicit */
function calls(Id $explicit): void
{
    $implicit = new Id();
    \PHPStan\dumpType($implicit);
    load($implicit);
    load($explicit);
    load(new Id());
    takes(new Untyped());
    takesCollection(new Collection());
    takesCollection(new Collection([1 => 2]));
    takesCollection(new Collection(['a' => 1]));
    $holder = new Holder();
    $holder->id = new Id();
}

/** @return Id<Foo> */
function returned(): Id
{
    return new Id();
}

/** @template TKey of array-key */
class KeyOf
{
    /** @param TKey $key */
    public function __construct(public mixed $key) {}
}

/** @template TKey of array-key */
class KeyFromCallable
{
    /** @param callable(): TKey $f */
    public function __construct(public mixed $f) {}
}

/** @template TKey of array-key */
class KeyFromGenerator
{
    /** @param \Generator<TKey, mixed, mixed, void> $g */
    public function __construct(public \Generator $g) {}
}

/** @template TKey of array-key */
class KeyFromIterable
{
    /** @param iterable<TKey, mixed> $g */
    public function __construct(public iterable $g) {}
}

/**
 * @template TKey of array-key
 * @template-covariant TValue
 */
class Lazy
{
    /** @param (\Closure(): \Generator<TKey, TValue, mixed, void>)|iterable<TKey, TValue>|null $source */
    public function __construct(public mixed $source = null) {}
}

/**
 * @template T of array-key
 * @param T $t
 * @return list<T>
 */
function keys(mixed $t): array
{
    return [$t];
}

/**
 * @param \Generator<mixed, mixed, mixed, void> $generator
 * @param \Iterator<string, int> $typed
 */
function unaccepted(mixed $mixed, \Generator $generator, int|string|object $wide, \Iterator $typed): void
{
    \PHPStan\dumpType(new KeyOf($mixed));
    \PHPStan\dumpType(new KeyOf($wide));
    \PHPStan\dumpType(new KeyOf('a'));
    \PHPStan\dumpType(new KeyFromCallable(fn () => $mixed));
    \PHPStan\dumpType(new KeyFromGenerator($generator));
    \PHPStan\dumpType(new KeyFromIterable($generator));
    \PHPStan\dumpType(new Lazy(static fn () => yield $mixed => 1));
    \PHPStan\dumpType(new Lazy(static fn () => yield from $typed));
    \PHPStan\dumpType(keys($mixed));
}

/**
 * @template T
 * @param T $t
 * @return T
 */
function same(mixed $t): mixed
{
    return $t;
}

/**
 * @template T
 * @return T
 */
function unresolved(): mixed
{
    throw new \Exception();
}

/**
 * @template TKey of array-key
 * @template-covariant TValue
 */
class Chain
{
    /** @param iterable<TKey, TValue>|null $items */
    public function __construct(public mixed $items = null) {}

    /**
     * @template TMapValue
     * @param callable(TValue, TKey): TMapValue $callback
     * @return static<TKey, TMapValue>
     */
    public function map(callable $callback): static
    {
        throw new \Exception();
    }

    /**
     * @param callable(TValue, TKey): bool $callback
     * @return self<TKey, TValue>
     */
    public function filter(callable $callback): self
    {
        return $this;
    }

    /**
     * @template T
     * @param T $t
     * @return T
     */
    public function same(mixed $t): mixed
    {
        return $t;
    }
}

function wantsString(string $s): void {}

/**
 * @template V
 * @template R
 * @param array<V> $values
 * @param callable(V): R $callback
 * @return R
 */
function transform(array $values, callable $callback): mixed
{
    return $callback($values[0]);
}

/** @param array<mixed> $explicit */
function implicitMixed(array $manifest, array $explicit, mixed $explicitNarrowed): void
{
    wantsString(same($manifest['a']));
    wantsString(same($explicit['a']));
    wantsString(unresolved());
    wantsString((new Chain())->same($manifest['a']));
    (new Chain($manifest['entries'] ?? []))
        ->map(fn ($import) => $manifest[$import])
        ->filter(fn ($chunk) => str_ends_with($chunk['file'], '.js'));
    (new Chain($explicit['entries'] ?? []))
        ->filter(fn ($chunk) => str_ends_with($chunk['file'], '.js'));
    $narrowed = $manifest['b'];
    if ($narrowed instanceof Chain) {
        return;
    }
    wantsString(same($narrowed));
    if ($explicitNarrowed instanceof Chain) {
        return;
    }
    wantsString(same($explicitNarrowed));
    wantsString(transform([$manifest], fn (array $entry) => $entry['x']));
    wantsString(transform([$manifest], fn ($entry) => $manifest['x']));
    wantsString(transform([$manifest], function (array $entry) {
        return $entry['x'];
    }));
    (new Chain([$manifest['a']]))
        ->map(function ($path) {
            return rand() ? 'a' . $path : $path;
        })
        ->map(fn ($path) => wantsString($path));
}

/**
 * @template TK of array-key
 * @template TV
 * @template TL of list<TV>
 * @template TS of array{a: TK, b?: TV}
 * @template TI of \Iterator<TK, TL>
 */
class Related
{
    /** @param TL $list */
    public function list(array $list): void {}

    /** @param TS $shape */
    public function shape(array $shape): void {}

    /** @param TI $iterator */
    public function iterator(\Iterator $iterator): void {}
}

/**
 * @template TK of array-key
 * @template TI of \Iterator<TK, mixed>
 */
class Keyed
{
    /** @param TK $key */
    public function __construct(public int|string $key) {}

    /** @param TI $iterator */
    public function iterator(\Iterator $iterator): void {}
}

/**
 * @template T of \Countable
 * @template TName of class-string<T>
 * @template TCall of callable(T): string
 */
class Unsupported
{
    /** @param TName $name */
    public function name($name): void {}

    /** @param TCall $call */
    public function call($call): void {}
}

/** @param array<mixed> $values */
function boundsOfOtherTemplates(array $values): void
{
    \PHPStan\dumpType(new Related());
    (new Related())->list([1, 'a']);
    (new Related())->list(['k' => 1]);
    (new Related())->shape(['a' => 'x', 'b' => $values['b']]);
    (new Related())->shape(['a' => 1.5]);
    (new Related())->iterator(new \ArrayIterator([[1]]));
    (new Related())->iterator(new \ArrayIterator([1]));
    (new Keyed('a'))->iterator(new \ArrayIterator(['a' => 1]));
    (new Keyed('a'))->iterator(new \ArrayIterator([1]));
    \PHPStan\dumpType(new Unsupported());
    (new Unsupported())->name(\stdClass::class);
    (new Unsupported())->call(fn (int $i) => $i);
}
