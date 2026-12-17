<?php

declare(strict_types=1);

namespace App;

final class Uses
{
    public function run(): void
    {
        defer(static function (): void {}, 'channel-name');
        defer(static function (): void {}, 'channel-name', true, 'extra');
        swoole_coroutine_defer(static function (): void {}, 'extra');
        array_key_last([1], true);
    }
}
