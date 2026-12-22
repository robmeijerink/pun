<?php

namespace Pun\Oracle\SafeStrict;

/** @return list<int> */
function items(): array
{
    return [];
}

array_values(items());
new \ArrayIterator(items());
-----
<?php

declare(strict_types=1);

namespace Pun\Oracle\SafeStrict;

/** @return list<int> */
function items(): array
{
    return [];
}

array_values(items());
new \ArrayIterator(items());
