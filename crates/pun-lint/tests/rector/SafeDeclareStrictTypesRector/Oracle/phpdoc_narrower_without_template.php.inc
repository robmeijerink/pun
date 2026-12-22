<?php

namespace Pun\Oracle\SafeStrict;

function wrap(mixed $value): void
{
}

/** @return array{int, int} */
function pair(): array
{
    return [1, 2];
}

wrap(pair());
-----
<?php

declare(strict_types=1);

namespace Pun\Oracle\SafeStrict;

function wrap(mixed $value): void
{
}

/** @return array{int, int} */
function pair(): array
{
    return [1, 2];
}

wrap(pair());
