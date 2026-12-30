<?php

namespace App;

use App\Facades\Clock;
use App\Facades\License;

use function PHPStan\dumpType;

function probe(): void
{
    dumpType(License::status());
    dumpType(Clock::year());
}
