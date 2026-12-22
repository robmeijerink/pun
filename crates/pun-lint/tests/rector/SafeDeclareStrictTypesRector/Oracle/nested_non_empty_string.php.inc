<?php

namespace Pun\Oracle\SafeStrict;

/** @param array{non-empty-string} $value */
function wrap(array $value): void
{
}

function greet(string $name): void
{
    wrap(["Hello " . $name]);
}
-----
<?php

declare(strict_types=1);

namespace Pun\Oracle\SafeStrict;

/** @param array{non-empty-string} $value */
function wrap(array $value): void
{
}

function greet(string $name): void
{
    wrap(["Hello " . $name]);
}
