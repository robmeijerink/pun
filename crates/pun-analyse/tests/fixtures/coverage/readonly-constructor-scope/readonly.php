<?php

declare(strict_types=1);

namespace ReadonlyConstructorProperty;

use Closure;

final class Reader
{
    private readonly Closure $rows;
    private readonly array $items;

    /**
     * @param Closure(string): list<int> $rows
     * @param list<string> $items
     */
    public function __construct(Closure $rows, array $items)
    {
        $this->rows = $rows;
        $this->items = $items;
    }

    public function show(): void
    {
        \PHPStan\dumpType($this->rows);
        \PHPStan\dumpType($this->items);
    }
}

final readonly class Bundle
{
    private Closure $rows;
    private array $items;

    /**
     * @param Closure(string): list<int> $rows
     * @param list<string> $items
     */
    public function __construct(Closure $rows, array $items)
    {
        $this->rows = $rows;
        $this->items = $items;
    }

    public function show(): void
    {
        \PHPStan\dumpType($this->rows);
        \PHPStan\dumpType($this->items);
    }
}

final class Mutable
{
    private Closure $rows;
    private array $items;

    /**
     * @param Closure(string): list<int> $rows
     * @param list<string> $items
     */
    public function __construct(Closure $rows, array $items)
    {
        $this->rows = $rows;
        $this->items = $items;
    }

    public function show(): void
    {
        \PHPStan\dumpType($this->rows);
        \PHPStan\dumpType($this->items);
    }
}
