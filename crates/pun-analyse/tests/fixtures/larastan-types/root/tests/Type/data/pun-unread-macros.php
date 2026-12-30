<?php

namespace PunUnreadMacros;

use Illuminate\Support\Facades\Route;
use Illuminate\Support\Traits\Macroable;

class Mixin
{
    public function punFromMixin(): \Closure
    {
        return fn (): int => 1;
    }
}

final class ByMixin
{
    use Macroable;
}

final class ByName
{
    use Macroable;
}

final class ByClosure
{
    use Macroable;
}

final class Readable
{
    use Macroable;
}

$mixin = new Mixin();
ByMixin::mixin($mixin);
Route::mixin($mixin);
ByName::macro(sprintf('pun%s', 'Name'), fn (): int => 1);
$closure = fn (): int => 1;
ByClosure::macro('punClosure', $closure);
Readable::macro('punReadable', fn (): int => 1);

final class Calls
{
    public function registered(): void
    {
        ByMixin::punFromMixin();
        Route::punFromMixin();
        ByName::punName();
        ByClosure::punClosure();
        Readable::punReadable();
    }

    public function undefined(): void
    {
        Readable::punFromMixin();
    }
}
