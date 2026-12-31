<?php

namespace App;

use function PHPStan\dumpType;

final class User
{
    public bool $active = false;

    public ?User $friend = null;
}

function aborted(?User $user): void
{
    abort_unless($user?->active, 404);
    dumpType($user);
}

function thrown(?User $user): void
{
    throw_unless($user?->friend, new \RuntimeException());
    dumpType($user);
    dumpType($user->friend);
}
