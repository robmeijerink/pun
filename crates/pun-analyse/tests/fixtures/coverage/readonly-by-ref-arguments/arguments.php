<?php

declare(strict_types=1);

namespace ReadonlyByRefArguments;

final class Native
{
    /** @param list<int> $items */
    public function __construct(public readonly array $items)
    {
    }

    public function sorted(): void
    {
        sort($this->items);
    }
}

final class DocTagged
{
    /**
     * @readonly
     * @var list<int>
     */
    public array $items;

    /**
     * @readonly
     * @var list<int>
     */
    public static array $all;

    /** @param list<int> $items */
    public function __construct(array $items)
    {
        $this->items = $items;
    }

    public function sorted(): void
    {
        sort($this->items);
        sort(self::$all);
        sort(static::$all);
    }
}

/** @immutable */
final class Immutable
{
    /** @var list<int> */
    public array $items;

    /** @param list<int> $items */
    public function __construct(array $items)
    {
        $this->items = $items;
    }

    public function sorted(): void
    {
        sort($this->items);
    }
}

final class Constructor
{
    /** @var list<int> */
    public readonly array $items;

    /** @param list<int> $items */
    public function __construct(array $items)
    {
        sort($items);
        $this->take($items);
        sort($this->items);
    }

    /** @param list<int> $a */
    public function take(array &$a): void
    {
        $a = [];
    }
}

final class Plain
{
    /** @var list<int> */
    public array $items = [];

    /** @var list<int> */
    public static array $all = [];

    public function sorted(): void
    {
        sort($this->items);
        sort(self::$all);
        sort(static::$all);
        $this->take($this->items);
        self::takeStatic(self::$all);
    }

    /** @param list<int> $a */
    public function take(array &$a): void
    {
        $a = [];
    }

    /** @param list<int> $a */
    public static function takeStatic(array &$a): void
    {
        $a = [];
    }
}

final class Calls
{
    /** @param list<int> $items */
    public function __construct(public readonly array $items)
    {
    }

    /** @param list<int> $a */
    public function take(array &$a): void
    {
        $a = [];
    }

    /** @param list<int> $a */
    public static function takeStatic(array &$a): void
    {
        $a = [];
    }

    /** @param list<int> $a */
    public function byValue(array $a): void
    {
        echo count($a);
    }

    public function run(): void
    {
        $this->take($this->items);
        self::takeStatic($this->items);
        static::takeStatic(a: $this->items);
        $this->byValue($this->items);
        sort(array: $this->items);
    }
}
