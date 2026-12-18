<?php

declare(strict_types=1);

namespace ReadonlyConstructorScope;

final class EarlyReturn
{
    private readonly int $count;

    public function __construct(bool $empty)
    {
        if ($empty) {
            $this->count = 0;
            return;
        }
        $this->count = 5;
    }

    public function show(): void
    {
        \PHPStan\dumpType($this->count);
    }
}

final class Unserializes
{
    private readonly int $count;

    public function __construct()
    {
        $this->count = 5;
    }

    /** @param array<mixed> $data */
    public function __unserialize(array $data): void
    {
    }

    public function show(): void
    {
        \PHPStan\dumpType($this->count);
    }
}

final class Wakes
{
    private readonly int $count;

    public function __construct()
    {
        $this->count = 5;
    }

    public function __wakeup(): void
    {
    }

    public function show(): void
    {
        \PHPStan\dumpType($this->count);
    }
}

final class Sleeps
{
    private readonly int $count;

    public function __construct()
    {
        $this->count = 5;
    }

    /** @return list<string> */
    public function __sleep(): array
    {
        return [];
    }

    public function show(): void
    {
        \PHPStan\dumpType($this->count);
    }
}

final class Serializes
{
    private readonly int $count;

    public function __construct()
    {
        $this->count = 5;
    }

    /** @return array<mixed> */
    public function __serialize(): array
    {
        return [];
    }

    public function show(): void
    {
        \PHPStan\dumpType($this->count);
    }
}

abstract class SerializableBase implements \Serializable
{
    public function serialize(): string
    {
        return '';
    }

    public function unserialize(string $data): void
    {
    }
}

abstract class InheritsUnserialize extends SerializableBase
{
    private readonly int $count;

    public function __construct()
    {
        $this->count = 5;
    }

    public function show(): void
    {
        \PHPStan\dumpType($this->count);
    }
}

class Base
{
    public function __construct(protected readonly int $count)
    {
    }
}

final class Child extends Base
{
    public function __construct(int $count)
    {
        parent::__construct($count);
        assert($this->count === 3);
    }

    public function show(): void
    {
        \PHPStan\dumpType($this->count);
    }
}

final class Inner
{
    public function __construct(public readonly int $value)
    {
    }
}

final class Outer
{
    public function __construct(private readonly Inner $inner)
    {
        assert($this->inner->value === 7);
    }

    public function show(): void
    {
        \PHPStan\dumpType($this->inner->value);
    }
}

final class Throws
{
    private readonly int $count;

    public function __construct()
    {
        $this->count = 5;
        throw new \RuntimeException();
    }

    public function show(): void
    {
        \PHPStan\dumpType($this->count);
    }
}

final class AfterCall
{
    private readonly int $count;

    public function __construct()
    {
        $this->count = 5;
    }

    public function other(): void
    {
    }

    public function show(): void
    {
        $this->other();
        \PHPStan\dumpType($this->count);
    }

    public static function make(): void
    {
    }
}

final class OnlyOnePath
{
    private readonly int $count;

    public function __construct(bool $c)
    {
        if ($c) {
            $this->count = 1;
            return;
        }
        $this->count = 2;
        if (rand(0, 1)) {
            return;
        }
        $this->count2();
    }

    private function count2(): void
    {
    }

    public function show(): void
    {
        \PHPStan\dumpType($this->count);
    }
}
