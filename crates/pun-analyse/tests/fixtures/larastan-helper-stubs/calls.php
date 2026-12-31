<?php

function probe(int|string|bool|null $a, int|string|bool|null $b): void
{
    if (filled($a)) {
        \PHPStan\dumpType($a);
    } else {
        \PHPStan\dumpType($a);
    }
    if (blank($b)) {
        \PHPStan\dumpType($b);
    } else {
        \PHPStan\dumpType($b);
    }
}
