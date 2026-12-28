<?php

namespace PunModelTemplateAll;

use App\Account;
use App\User;
use Illuminate\Database\Eloquent\Collection;
use Illuminate\Database\Eloquent\Model;

use function PHPStan\Testing\assertType;

/**
 * @template TModel of Model
 * @template TAccount of Account
 * @param  class-string<TModel>  $modelClass
 * @param  class-string<TAccount>  $accountClass
 * @param  class-string<User>  $userClass
 */
function test(string $modelClass, string $accountClass, string $userClass): void
{
    assertType('Illuminate\Database\Eloquent\Collection<int, TModel of Illuminate\Database\Eloquent\Model (function PunModelTemplateAll\test(), argument)>', $modelClass::all());
    assertType('App\AccountCollection<int, TAccount of App\Account (function PunModelTemplateAll\test(), argument)>', $accountClass::all());
    assertType('Illuminate\Database\Eloquent\Collection<int, App\User>', $userClass::all());
}

/**
 * @template TModel of Model
 */
abstract class Repository
{
    /** @param  class-string<TModel>  $modelClass */
    public function __construct(public string $modelClass)
    {
    }

    /** @return Collection<int, TModel> */
    public function all(): Collection
    {
        assertType('Illuminate\Database\Eloquent\Collection<int, TModel of Illuminate\Database\Eloquent\Model (class PunModelTemplateAll\Repository, argument)>', $this->modelClass::all());

        return $this->modelClass::all();
    }
}

final class CollectionOf
{
    /**
     * @template TAccount of Account
     * @param  class-string<TAccount>  $accountClass
     * @return collection-of<TAccount>
     */
    public function accounts(string $accountClass): Collection
    {
        return $accountClass::all();
    }

    /**
     * @template TModel of Model
     * @param  class-string<TModel>  $modelClass
     * @return collection-of<TModel>
     */
    public function users(string $modelClass): Collection
    {
        return User::all();
    }
}
