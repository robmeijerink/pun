<?php

namespace App;

use PHPUnit\Framework\TestCase;

class A
{
}

final class ByReferenceTest extends TestCase
{
    public function test(): void
    {
        $ready = 1;
        $find = function ($o) use (&$ready) {
            $this->assertInstanceOf(A::class, $o);

            return $ready;
        };
    }
}
-----
<?php

namespace App;

use PHPUnit\Framework\TestCase;

class A
{
}

final class ByReferenceTest extends TestCase
{
    public function test(): void
    {
        $ready = 1;
        $find = function ($o) use (&$ready): int {
            $this->assertInstanceOf(A::class, $o);

            return $ready;
        };
    }
}
