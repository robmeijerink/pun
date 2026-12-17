<?php

declare(strict_types=1);

namespace App;

final class Box
{
    public static function make(): self
    {
        return new self;
    }
}

function box(): Box
{
    static $box;

    return $box ??= Box::make();
}

function before(): void
{
    static $box;
    \PHPStan\dumpType($box);
    $box ??= Box::make();
}

function counter(): void
{
    static $count = 0;
    \PHPStan\dumpType($count);
    $count = 1;
}

function untouched(): void
{
    static $never;
    \PHPStan\dumpType($never);
}
