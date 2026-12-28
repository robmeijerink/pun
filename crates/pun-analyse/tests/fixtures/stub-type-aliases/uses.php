<?php

namespace App;

use Lib\Child;
use Lib\Importer;
use Lib\Redefined;
use Lib\Replaced;
use Lib\Undocumented;

/** @phpstan-import-type Stubbed from Replaced */
class Uses
{
    /** @param Stubbed $stubbed */
    public function run(Replaced $replaced, Undocumented $undocumented, Child $child, Importer $importer, Redefined $redefined, $stubbed): void
    {
        $replaced->original(1);
        $replaced->original('a');
        $replaced->stubbed('a');
        $replaced->stubbed(1);
        $child->stubbed('a');
        $child->stubbed(1);
        $undocumented->original(1);
        $undocumented->original('a');
        $undocumented->stubbed(1);
        $undocumented->stubbed('a');
        $importer->imported('a');
        $importer->imported(1);
        $redefined->original(1);
        $redefined->original('a');
        \PHPStan\dumpType($stubbed);
    }
}
