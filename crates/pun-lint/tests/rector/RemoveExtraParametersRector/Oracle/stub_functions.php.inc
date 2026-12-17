<?php

namespace App;

function f()
{
    defer(static function (): void {}, 'channel-name');
    defer(static function (): void {}, 'channel-name', true);
    swoole_coroutine_defer(static function (): void {}, 'extra');
    apcu_enabled(1);
    array_key_last([1], 'extra');
    closedir(null, 1);
}
-----
<?php

namespace App;

function f()
{
    defer(static function (): void {}, 'channel-name');
    defer(static function (): void {}, 'channel-name', true);
    swoole_coroutine_defer(static function (): void {}, 'extra');
    apcu_enabled(1);
    array_key_last([1]);
    closedir(null);
}
