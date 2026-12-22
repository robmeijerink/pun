<?php

it('is bound without a directory', function (): void {
    \PHPStan\dumpType($this);
    \PHPStan\dumpType($this->makeBox());
});
