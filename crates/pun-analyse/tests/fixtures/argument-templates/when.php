<?php

declare(strict_types=1);

namespace ArgumentTemplates;

class Model {}

final class User extends Model {}

/** @template TModel of Model */
class Query
{
    /**
     * @template TReturn
     *
     * @param  callable($this): TReturn  $callback
     * @return (TReturn is void|null ? $this : TReturn)
     */
    public function when(callable $callback): mixed
    {
        return $callback($this) ?? $this;
    }

    /** @return $this */
    public function where(): static
    {
        return $this;
    }
}

interface Picker
{
    /**
     * @template TPicked
     *
     * @param  callable(TPicked): void  $callback
     * @return TPicked
     */
    public function picked(callable $callback): mixed;
}

/** @template TRow of Model */
abstract class Rows
{
    /** @return Query<TRow> */
    abstract public function rows(): Query;

    public function classTemplate(): void
    {
        \PHPStan\dumpType($this->rows()->when(static function (Query $rows): void {}));
        \PHPStan\dumpType($this->rows()->when(static fn (Query $rows): Query => $rows->where()));
        \PHPStan\dumpType($this->rows()->when(static fn ($rows) => $rows->where()));
    }

    /**
     * @template TQuery of Query<TRow>
     *
     * @param  TQuery  $rows
     * @return TQuery
     */
    public static function methodTemplate(Query $rows, bool $again): Query
    {
        \PHPStan\dumpType($rows->when(static fn (Query $rows): Query => $rows->where()));
        if ($again) {
            \PHPStan\dumpType(self::methodTemplate($rows, false));
        }

        return $rows;
    }

    /** @param Query<User> $users */
    public function concrete(Query $users, Picker $picker): void
    {
        \PHPStan\dumpType($users->when(static function (Query $rows): void {}));
        \PHPStan\dumpType($picker->picked(static function (User $user): void {}));
    }
}
