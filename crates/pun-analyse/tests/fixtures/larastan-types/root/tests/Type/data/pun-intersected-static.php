<?php

declare(strict_types=1);

namespace PunIntersectedStatic;

use Illuminate\Database\Eloquent\Builder;
use Illuminate\Database\Eloquent\Model;

use function PHPStan\Testing\assertType;

/**
 * @phpstan-require-extends Model
 */
interface Publishable
{
    /**
     * @return Builder<Model&static>
     */
    public static function scheduledQuery(): Builder;

    /**
     * @return list<Model&static>
     */
    public static function scheduled(): array;

    /**
     * @return list<static>
     */
    public static function drafts(): array;
}

class Base
{
}

interface Plain
{
    /**
     * @return list<Base&static>
     */
    public static function all(): array;
}

/**
 * @template TModel of Model&Publishable
 *
 * @param class-string<Model&Publishable> $class
 * @param class-string<Base&Plain> $plain
 * @param class-string<TModel> $template
 */
function types(string $class, string $plain, Model&Publishable $record, string $template): void
{
    assertType('Illuminate\Database\Eloquent\Builder<Illuminate\Database\Eloquent\Model&PunIntersectedStatic\Publishable>', $class::scheduledQuery());
    assertType('Illuminate\Database\Eloquent\Collection<int, Illuminate\Database\Eloquent\Model&PunIntersectedStatic\Publishable>', $class::scheduledQuery()->get());
    assertType('list<Illuminate\Database\Eloquent\Model&PunIntersectedStatic\Publishable>', $class::scheduled());
    assertType('list<Illuminate\Database\Eloquent\Model&PunIntersectedStatic\Publishable>', $record::scheduled());
    assertType('list<Illuminate\Database\Eloquent\Model&PunIntersectedStatic\Publishable>', $class::drafts());
    assertType('list<PunIntersectedStatic\Base&PunIntersectedStatic\Plain>', $plain::all());
    assertType('Illuminate\Database\Eloquent\Builder<TModel of Illuminate\Database\Eloquent\Model&PunIntersectedStatic\Publishable (function PunIntersectedStatic\types(), argument)>', $template::scheduledQuery());
}
