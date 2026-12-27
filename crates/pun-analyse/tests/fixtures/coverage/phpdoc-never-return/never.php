<?php

declare(strict_types=1);

namespace PhpdocNeverReturn;

class Command
{
    /** @return never */
    public function handle(bool $ok)
    {
        if ($ok) {
            return 1;
        }
        return 0;
    }

    public function native(bool $ok): never
    {
        if ($ok) {
            return;
        }
        throw new \RuntimeException();
    }
}

/** @return never */
function stop(): void
{
    return;
}

$closure = /** @return never */ function () {
    return 1;
};
