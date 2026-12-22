<?php

use Tests\MakesBoxes;
use Tests\TestCase;

uses(TestCase::class, MakesBoxes::class);

test('is bound in its own file', function (): void {
    \PHPStan\dumpType($this);
    \PHPStan\dumpType($this->brand());
    \PHPStan\dumpType($this->makeBox());
    \PHPStan\dumpType($this->secret());
    $this->missing();
    \PHPStan\dumpType(test()->makeBox());
    \PHPStan\dumpType(test()->secret());
});
