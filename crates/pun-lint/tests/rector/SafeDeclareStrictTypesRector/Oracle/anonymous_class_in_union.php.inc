<?php

namespace Pun\Oracle\SafeStrict;

interface Shape {}
final class Real implements Shape {}
function take(Shape $s): void {}
function go(bool $b, Real $real): void
{
    take($b ? new class implements Shape { public function __construct() {} } : $real);
}
