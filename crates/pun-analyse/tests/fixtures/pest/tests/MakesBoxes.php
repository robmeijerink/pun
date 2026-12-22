<?php

namespace Tests;

trait MakesBoxes
{
    public function makeBox(): Box
    {
        return new Box();
    }

    private function secret(): int
    {
        return 1;
    }
}
