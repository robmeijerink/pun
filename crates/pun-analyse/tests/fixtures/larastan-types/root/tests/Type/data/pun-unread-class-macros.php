<?php

namespace PunUnreadClassMacros;

use Illuminate\Support\Traits\Macroable;

final class First
{
    use Macroable;
}

final class Second
{
    use Macroable;
}

foreach ([First::class, Second::class] as $class) {
    $class::macro('punLooped', fn (): int => 1);
}

function calls(): void
{
    First::punLooped();
    Second::punLooped();
}
