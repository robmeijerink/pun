<?php

namespace Pun\Oracle\SafeStrict;

function wrap(string $value): void
{
}

/** @return class-string */
function name(): string
{
    return "stdClass";
}

wrap(name());
-----
<?php

declare(strict_types=1);

namespace Pun\Oracle\SafeStrict;

function wrap(string $value): void
{
}

/** @return class-string */
function name(): string
{
    return "stdClass";
}

wrap(name());
