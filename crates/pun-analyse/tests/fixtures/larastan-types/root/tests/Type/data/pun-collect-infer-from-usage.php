<?php

namespace PunCollectInferFromUsage;

use function PHPStan\Testing\assertType;

function takesString(string $s): void {}

function test(): void
{
    assertType('Illuminate\Support\Collection<*NEVER*, *NEVER*>', collect());
    assertType('array{}', collect()->all());
    assertType('array{}', collect([])->all());
    assertType('array<0, 1>', collect([1])->all());
    takesString(collect()->all());
    takesString(collect([])->all());
}
