<?php

declare(strict_types=1);

namespace App;

use Illuminate\Database\Eloquent\Model;
use Illuminate\Database\Eloquent\Relations\BelongsToMany;
use Illuminate\Database\Eloquent\Relations\Pivot;

use function PHPStan\dumpType;

final class Membership extends Pivot
{
}

final class Member extends Model
{
}

final class Team extends Model
{
    /** @return BelongsToMany<Member, $this, Membership, 'pivot'> */
    public function members(): BelongsToMany
    {
        return $this->belongsToMany(Member::class)->using(Membership::class);
    }

    /** @return BelongsToMany<Member, $this, Membership, 'membership'> */
    public function memberships(): BelongsToMany
    {
        return $this->belongsToMany(Member::class)->using(Membership::class)->as('membership');
    }
}

function membership(Team $team): ?Membership
{
    dumpType($team->members()->first());
    dumpType($team->memberships()->first());

    return $team->members()->first()?->pivot;
}
