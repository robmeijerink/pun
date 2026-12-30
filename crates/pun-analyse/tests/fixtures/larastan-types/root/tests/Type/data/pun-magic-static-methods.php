<?php

namespace PunMagicStaticMethods;

use Carbon\Carbon;
use Illuminate\Support\Arr;
use Illuminate\Support\Str;
use Illuminate\Support\Traits\Macroable;
use Illuminate\Validation\Rule;

final class OwnMacroable
{
    use Macroable;
}

/**
 * @method static string tagged()
 */
final class OwnCallStatic
{
    /** @param array<mixed> $arguments */
    public static function __callStatic(string $name, array $arguments): mixed
    {
        return null;
    }
}

final class Calls
{
    public function undefined(): void
    {
        Str::slugg('x');
        Arr::gett(['a' => 1], 'a');
        Rule::enumm('x');
        OwnMacroable::nothing();
        OwnCallStatic::anything();
        Carbon::nowww();
    }

    public function declared(): void
    {
        Str::slug('x');
        Arr::get(['a' => 1], 'a');
        Rule::in(['a']);
        OwnMacroable::hasMacro('x');
        OwnCallStatic::tagged();
        Carbon::now();
    }
}
