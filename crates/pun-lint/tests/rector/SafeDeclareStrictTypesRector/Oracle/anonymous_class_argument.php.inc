<?php

namespace Pun\Oracle\SafeStrict;

interface Shape {}
function take(Shape $s): void {}
take(new class implements Shape { public function __construct() {} });
