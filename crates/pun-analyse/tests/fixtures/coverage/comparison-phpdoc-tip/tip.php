<?php

declare(strict_types=1);

namespace ComparisonPhpDocTip;

/** @param 1 $x */
function issue(int $x): void
{
    echo 0;
    if ($x === 2) {
        echo 1;
    }
}

/**
 * @param lowercase-string $lower
 * @param 'AB'|'CD' $constants
 * @param positive-int $positive
 */
function strict(string $lower, string $constants, int $positive, int $n): void
{
    // decided by the PHPDoc types: the tip
    if ($lower === 'AB') {
        echo 1;
    }
    if ($positive === 0) {
        echo 2;
    }
    if ($constants !== 'EF') {
        echo 3;
    }
    // decided by the native types: no tip
    if ($n === 'a') {
        echo 4;
    }
    if ($n === null) {
        echo 5;
    }
    if (strval($n) === 5) {
        echo 6;
    }
    // count() and sizeof() of a literal array are not decided natively
    if (count([1]) === 1) {
        echo 7;
    }
    if (sizeof([1, 2]) === 3) {
        echo 8;
    }
}

/**
 * @param positive-int $positive
 */
function loose(int $positive, int $n): void
{
    echo 0;
    if ($positive == 0) {
        echo 1;
    }
}

/** @param positive-int $positive */
function number(int $positive, int $n): void
{
    if ($positive > 0) {
        echo 1;
    }
    if ($n > PHP_INT_MAX) {
        echo 2;
    }
}

/** @param positive-int $positive */
function numberAgain(int $positive): void
{
    echo 0;
    if ($positive <= 0) {
        echo 1;
    }
}

/** @param \DateTimeImmutable $phpDoc */
function instance(\DateTime $native, \DateTimeInterface $phpDoc): void
{
    if ($native instanceof \DateTimeInterface) {
        echo 1;
    }
    if ($phpDoc instanceof \DateTimeImmutable) {
        echo 2;
    }
}

/** @param \DateTimeImmutable $phpDoc */
function instanceAgain(\DateTimeInterface $phpDoc): void
{
    echo 0;
    if ($phpDoc instanceof \DateTime) {
        echo 1;
    }
}

/** @param 'a'|'b' $value */
function last(string $value): void
{
    if ($value === 'a') {
        echo 1;
    } elseif ($value === 'b') {
        echo 2;
    } else {
        echo 3;
    }
}

/** @param int $untyped */
function unhinted($untyped): void
{
    if ($untyped === 'a') {
        echo 1;
    }
}

final class Holder
{
    /** @var int */
    public $untyped = 0;

    public function compare(): void
    {
        if ($this->untyped === 'a') {
            echo 1;
        }
    }
}

final class Narrowed
{
    /** @var 1|2|3 */
    private int $n = 1;

    /** @var list<string> */
    private array $list = [];

    /** @var array<string, int> */
    private array $map = [];

    /** @var positive-int */
    private int $positive = 1;

    /** @throws \RuntimeException */
    private function work(): void
    {
        if (rand() === 1) {
            throw new \RuntimeException();
        }
    }

    // the value the body gave the property decides: no tip
    public function assigned(): void
    {
        $this->n = 2;
        if ($this->n === 3) {
            echo 1;
        }
    }

    public function assignedBeforeTheThrow(): void
    {
        $this->n = 2;
        try {
            $this->work();
        } catch (\RuntimeException) {
            if ($this->n === 4) {
                echo 1;
            }
        }
    }

    public function offsets(): void
    {
        $this->list[] = 'a';
        if ($this->list === []) {
            echo 1;
        }
        $this->map['a'] = 1;
        if ($this->map['a'] === 2) {
            echo 2;
        }
    }

    // the narrowing decides: no tip
    public function narrowed(int $k): void
    {
        if ($this->n > 1 && $k > 3) {
            if ($this->n === 1) {
                echo 1;
            }
        }
    }

    public function narrowedNumber(int $k): void
    {
        if ($this->positive > 5 && $k > 3) {
            if ($this->positive > 3) {
                echo 1;
            }
        }
    }

    /** @param 1|2|3 $p */
    public function narrowedParameter(int $p, int $k): void
    {
        while ($k-- > 0) {
            if ($p !== 2 && $k > 3) {
                if ($p === 2) {
                    echo 1;
                }
            }
        }
    }

    /** @param 1|2|3 $p */
    public function reassigned(int $p, int $k): void
    {
        while ($k-- > 0) {
            $x = $p;
            echo $x;
            $x = 9;
            if ($x === 8) {
                echo 1;
            }
        }
    }

    // the PHPDoc type decides, narrowed or not: the tip
    public function declared(int $k): void
    {
        if ($this->n > 1 && $k > 3) {
            if ($this->n === 4) {
                echo 1;
            }
        }
        if ($this->map['a'] === 'x') {
            echo 2;
        }
    }

    // the narrowing leaves one member of the PHPDoc type: the tip
    /** @param 'a'|'b' $value */
    public function exhausted(string $value, int $k): void
    {
        while ($k-- > 0) {
            if ($value !== 'a' && $k > 3) {
                if ($value === 'b') {
                    echo 1;
                }
            }
        }
    }

    // a variable with the property's name is not the property
    public function sameName(): void
    {
        $positive = 1;
        echo $positive;
        if ($this->positive === 0) {
            echo 1;
        }
    }
}
