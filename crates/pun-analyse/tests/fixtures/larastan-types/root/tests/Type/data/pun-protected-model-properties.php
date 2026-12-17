<?php

declare(strict_types=1);

namespace PunProtectedModelProperties;

use Illuminate\Database\Eloquent\Model;
use Illuminate\Database\Eloquent\Relations\HasMany;

use function PHPStan\Testing\assertType;

final class Change extends Model
{
}

final class ChangeSet extends Model
{
    /** @return HasMany<Change, $this> */
    public function changes(): HasMany
    {
        return $this->hasMany(Change::class);
    }

    public function inside(): void
    {
        assertType('array<string, mixed>', $this->changes);
    }
}

/**
 * @property array<string, mixed>|null $changes
 */
final class AuditLog extends Model
{
    protected $casts = ['changes' => 'array'];
}

final class PunModule extends Model
{
    protected $table = 'pun_modules';
}

final class Plain
{
    protected int $hidden = 1;
}

function consume(mixed ...$values): void
{
}

/** @return array<string, mixed> */
function changesOf(ChangeSet $changeSet, AuditLog $log, PunModule $module, Plain $plain): array
{
    assertType('Illuminate\Database\Eloquent\Collection<int, PunProtectedModelProperties\Change>', $changeSet->changes);
    assertType('array<string, mixed>|null', $log->changes);
    assertType('bool', $module->visible);
    consume($plain->hidden, $module->hidden);

    return $log->changes ?? [];
}
