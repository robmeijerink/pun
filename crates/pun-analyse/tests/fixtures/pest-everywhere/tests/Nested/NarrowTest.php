<?php

it('is bound twice', function (): void {
    \PHPStan\dumpType($this);
    \PHPStan\dumpType($this->makeBox());
});
