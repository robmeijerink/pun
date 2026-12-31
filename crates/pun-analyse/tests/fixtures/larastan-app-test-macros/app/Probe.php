<?php

namespace App;

use function PHPStan\dumpType;

function probe(Store $store): void
{
    dumpType($store->fromProvider());
    $store->fromTest();
}
