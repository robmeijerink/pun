<?php

namespace Tests;

use App\Store;
use PHPUnit\Framework\TestCase;

class StoreTest extends TestCase
{
    protected function setUp(): void
    {
        Store::macro('fromTest', fn (): int => 1);
    }
}
