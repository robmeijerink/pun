<?php

namespace Pun\Oracle\SafeStrict;

function take(object $s): void {}
take(new class { public function __construct() {} });
-----
<?php

declare(strict_types=1);

namespace Pun\Oracle\SafeStrict;

function take(object $s): void {}
take(new class { public function __construct() {} });
