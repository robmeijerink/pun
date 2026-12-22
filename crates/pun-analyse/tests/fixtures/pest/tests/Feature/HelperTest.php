<?php

function brandName(): string
{
    \PHPStan\dumpType(test());
    \PHPStan\dumpType(test()->unassigned);

    return test()->brand();
}

test('reads the current test case', function (): void {
    \PHPStan\dumpType(test());
    \PHPStan\dumpType(test('has a description'));
    test()->missing();
    brandName();
});
