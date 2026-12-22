<?php

namespace Pun\Oracle\SafeStrict;

/** @template T */
#[\Attribute]
final class Tag
{
    /** @param T $value */
    public function __construct(mixed $value)
    {
    }
}

#[Tag(1)]
final class Tagged
{
}
-----
<?php

declare(strict_types=1);

namespace Pun\Oracle\SafeStrict;

/** @template T */
#[\Attribute]
final class Tag
{
    /** @param T $value */
    public function __construct(mixed $value)
    {
    }
}

#[Tag(1)]
final class Tagged
{
}
