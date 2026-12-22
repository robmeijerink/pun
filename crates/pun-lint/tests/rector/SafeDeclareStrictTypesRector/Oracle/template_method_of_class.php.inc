<?php

namespace Pun\Oracle\SafeStrict;

/** @template T */
final class Box
{
    /** @param T $value */
    public function __construct(mixed $value)
    {
    }

    /** @param T $value */
    public function put(mixed $value): void
    {
    }
}

/** @param Box<int> $box */
function fill(Box $box, int $value): void
{
    $box->put($value);
    $box->put("a");
}

new Box(1);
-----
<?php

declare(strict_types=1);

namespace Pun\Oracle\SafeStrict;

/** @template T */
final class Box
{
    /** @param T $value */
    public function __construct(mixed $value)
    {
    }

    /** @param T $value */
    public function put(mixed $value): void
    {
    }
}

/** @param Box<int> $box */
function fill(Box $box, int $value): void
{
    $box->put($value);
    $box->put("a");
}

new Box(1);
