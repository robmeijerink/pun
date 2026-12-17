<?php

declare(strict_types=1);

namespace PunRequireExtendsIntersections;

use Illuminate\Database\Eloquent\Model;

use function PHPStan\Testing\assertType;

/**
 * @phpstan-require-extends Model
 */
interface Seoable
{
}

/**
 * @phpstan-require-extends Model
 */
interface SubSeoable extends Seoable
{
}

interface Plain
{
}

class User extends Model
{
}

/**
 * @phpstan-assert SubSeoable&User $record
 */
function assertSubUser(object $record): void
{
}

/**
 * @param class-string<Model&Seoable> $class
 */
function classString(string $class): ?string
{
    if (is_a($class, SubSeoable::class, true)) {
        assertType('class-string<Illuminate\Database\Eloquent\Model&PunRequireExtendsIntersections\SubSeoable>', $class);

        return $class;
    }

    return null;
}

function anotherMember(Seoable&Plain $record): ?object
{
    if ($record instanceof SubSeoable) {
        assertType('PunRequireExtendsIntersections\Plain&PunRequireExtendsIntersections\SubSeoable', $record);

        return $record;
    }

    return null;
}

function realAncestor(Seoable&Model&Plain $record): object
{
    assertSubUser($record);
    assertType('PunRequireExtendsIntersections\Plain&PunRequireExtendsIntersections\SubSeoable&PunRequireExtendsIntersections\User', $record);

    return $record;
}
