<?php

namespace FakeMockery;

interface LegacyMockInterface {}
interface MockInterface extends LegacyMockInterface {}

class Mockery
{
    /**
     * @template TMock of object
     * @param array<class-string<TMock>|TMock|Closure(LegacyMockInterface&MockInterface&TMock):LegacyMockInterface&MockInterface&TMock|array<TMock>> $args
     * @return LegacyMockInterface&MockInterface&TMock
     */
    public static function mock(...$args)
    {
        throw new \Exception();
    }

    /**
     * @param A|B&C $broken
     */
    public static function native(int $broken): void
    {
    }
}
