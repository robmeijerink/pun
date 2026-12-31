<?php

namespace App;

use ArrayObject;

$ready = false;

$find = function (string $name) use (&$ready) {
    return $ready && $name === 'a' ? new ArrayObject() : null;
};

$byValue = function (string $name) use ($ready) {
    return $ready && $name === 'a' ? new ArrayObject() : null;
};

final class Registry
{
    public static int $ready = 1;
}

trait Makes
{
    public function make(): void
    {
        $n = 1;
        $a = function () use (&$n) {
            return new parent($n);
        };
        $b = function () use (&$n) {
            return new parent(1);
        };
    }
}

final class Hooked
{
    public int $count {
        get {
            $ready = 1;
            $find = function () use (&$ready) {
                return $ready;
            };
            $after = function () use ($ready) {
                return $ready;
            };
            return 1;
        }
    }
}

function siblingAfterReference(): void
{
    $ready = false;
    $before = function () use ($ready) {
        return $ready;
    };
    $find = function () use (&$ready) {
        return $ready;
    };
    $after = function () use ($ready) {
        return $ready;
    };
}

function capturedNotReturned(): void
{
    $ready = false;
    $find = function () use (&$ready) {
        $ready = true;
        return 1;
    };
}

function capturedReadInCondition(): void
{
    $ready = false;
    $find = function () use (&$ready) {
        if ($ready) {
            return 1;
        }
        return 2;
    };
}

function twoReturns(bool $flag): void
{
    $ready = 1;
    $a = function () use (&$ready, $flag) {
        if ($flag) {
            return 2;
        }
        return $ready;
    };
    $b = function () use (&$ready, $flag) {
        $copy = $ready;
        return $copy;
    };
}

function referenceParameter(): void
{
    $find = function (int &$count) {
        return $count;
    };
}

function outerReferenceParameter(int &$count): void
{
    $find = function () use ($count) {
        return $count;
    };
}

function foreachReference(): void
{
    $find = function () {
        $all = [1, 2];
        foreach ($all as &$value) {
        }
        return $all;
    };
}

function assignedReference(): void
{
    $find = function () {
        $a = 1;
        $b = &$a;
        return $a;
    };
}

function returnedReferenceAssign(): void
{
    $find = function () {
        $a = 1;
        return $b = &$a;
    };
}

function returnsNestedReferenceClosure(): void
{
    $find = function () {
        $a = 1;
        return function () use (&$a) {
            return 1;
        };
    };
}

function returnsReferenceParameterArrow(): void
{
    $find = function () {
        return fn (int &$a) => 1;
    };
}

function staticPropertyOfTheSameName(): void
{
    $ready = 1;
    $find = function () use (&$ready) {
        return Registry::$ready;
    };
}

function staticPropertyVariableName(): void
{
    $ready = 'ready';
    $find = function () use (&$ready) {
        return Registry::$$ready === 1;
    };
}

function anonymousClassPropertyOfTheSameName(): void
{
    $ready = 1;
    $find = function () use (&$ready) {
        return new class {
            public $ready;
        };
    };
}

function interpolated(): void
{
    $ready = 1;
    $find = function () use (&$ready) {
        return "is $ready";
    };
}

function otherCase(): void
{
    $ready = 1;
    $Ready = 2;
    $find = function () use (&$ready, $Ready) {
        return $Ready;
    };
}

function castReference(): void
{
    $ready = 1;
    $find = function () use (&$ready) {
        return (int) $ready;
    };
}

function innerClosureReference(): void
{
    $ready = 1;
    $a = function () use ($ready) {
        $b = function () use (&$ready) {
            return 1;
        };
        return $ready;
    };
}
-----
<?php

namespace App;

use ArrayObject;

$ready = false;

$find = function (string $name) use (&$ready) {
    return $ready && $name === 'a' ? new ArrayObject() : null;
};

$byValue = function (string $name) use ($ready): null {
    return $ready && $name === 'a' ? new ArrayObject() : null;
};

final class Registry
{
    public static int $ready = 1;
}

trait Makes
{
    public function make(): void
    {
        $n = 1;
        $a = function () use (&$n) {
            return new parent($n);
        };
        $b = function () use (&$n): parent {
            return new parent(1);
        };
    }
}

final class Hooked
{
    public int $count {
        get {
            $ready = 1;
            $find = function () use (&$ready) {
                return $ready;
            };
            $after = function () use ($ready) {
                return $ready;
            };
            return 1;
        }
    }
}

function siblingAfterReference(): void
{
    $ready = false;
    $before = function () use ($ready): false {
        return $ready;
    };
    $find = function () use (&$ready) {
        return $ready;
    };
    $after = function () use ($ready) {
        return $ready;
    };
}

function capturedNotReturned(): void
{
    $ready = false;
    $find = function () use (&$ready): int {
        $ready = true;
        return 1;
    };
}

function capturedReadInCondition(): void
{
    $ready = false;
    $find = function () use (&$ready): int {
        if ($ready) {
            return 1;
        }
        return 2;
    };
}

function twoReturns(bool $flag): void
{
    $ready = 1;
    $a = function () use (&$ready, $flag) {
        if ($flag) {
            return 2;
        }
        return $ready;
    };
    $b = function () use (&$ready, $flag): int {
        $copy = $ready;
        return $copy;
    };
}

function referenceParameter(): void
{
    $find = function (int &$count) {
        return $count;
    };
}

function outerReferenceParameter(int &$count): void
{
    $find = function () use ($count) {
        return $count;
    };
}

function foreachReference(): void
{
    $find = function (): array {
        $all = [1, 2];
        foreach ($all as &$value) {
        }
        return $all;
    };
}

function assignedReference(): void
{
    $find = function (): int {
        $a = 1;
        $b = &$a;
        return $a;
    };
}

function returnedReferenceAssign(): void
{
    $find = function () {
        $a = 1;
        return $b = &$a;
    };
}

function returnsNestedReferenceClosure(): void
{
    $find = function () {
        $a = 1;
        return function () use (&$a): int {
            return 1;
        };
    };
}

function returnsReferenceParameterArrow(): void
{
    $find = function () {
        return fn (int &$a) => 1;
    };
}

function staticPropertyOfTheSameName(): void
{
    $ready = 1;
    $find = function () use (&$ready): int {
        return Registry::$ready;
    };
}

function staticPropertyVariableName(): void
{
    $ready = 'ready';
    $find = function () use (&$ready) {
        return Registry::$$ready === 1;
    };
}

function anonymousClassPropertyOfTheSameName(): void
{
    $ready = 1;
    $find = function () use (&$ready): object {
        return new class {
            public $ready;
        };
    };
}

function interpolated(): void
{
    $ready = 1;
    $find = function () use (&$ready) {
        return "is $ready";
    };
}

function otherCase(): void
{
    $ready = 1;
    $Ready = 2;
    $find = function () use (&$ready, $Ready): int {
        return $Ready;
    };
}

function castReference(): void
{
    $ready = 1;
    $find = function () use (&$ready) {
        return (int) $ready;
    };
}

function innerClosureReference(): void
{
    $ready = 1;
    $a = function () use ($ready) {
        $b = function () use (&$ready): int {
            return 1;
        };
        return $ready;
    };
}
