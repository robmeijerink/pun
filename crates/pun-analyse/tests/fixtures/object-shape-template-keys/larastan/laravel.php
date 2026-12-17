<?php

// Laravel 13.44's declarations the probe reaches, with their signatures and PHPDoc, without their bodies.

namespace Illuminate\Database\Eloquent {
    abstract class Model
    {
        /**
         * Define a many-to-many relationship.
         *
         * @template TRelatedModel of \Illuminate\Database\Eloquent\Model
         * @template TPivotModel of \Illuminate\Database\Eloquent\Relations\Pivot = \Illuminate\Database\Eloquent\Relations\Pivot
         * @template TPivotTable of string|null
         *
         * @param  class-string<TRelatedModel>  $related
         * @param  class-string<TPivotModel>|TPivotTable  $table
         * @param  string|null  $foreignPivotKey
         * @param  string|null  $relatedPivotKey
         * @param  string|null  $parentKey
         * @param  string|null  $relatedKey
         * @param  string|null  $relation
         * @return \Illuminate\Database\Eloquent\Relations\BelongsToMany<TRelatedModel, $this, TPivotModel>
         */
        public function belongsToMany($related, $table = null, $foreignPivotKey = null, $relatedPivotKey = null, $parentKey = null, $relatedKey = null, $relation = null)
        {
        }

        /**
         * Dynamically retrieve attributes on the model.
         *
         * @param  string  $key
         * @return mixed
         */
        public function __get($key)
        {
        }
    }

    /**
     * @template TKey of array-key
     * @template TModel of \Illuminate\Database\Eloquent\Model
     */
    class Collection
    {
    }
}

namespace Illuminate\Database\Eloquent\Relations {
    /**
     * @template TRelatedModel of \Illuminate\Database\Eloquent\Model
     * @template TDeclaringModel of \Illuminate\Database\Eloquent\Model
     * @template TResult
     */
    abstract class Relation
    {
    }

    class Pivot extends \Illuminate\Database\Eloquent\Model
    {
    }

    /**
     * @template TRelatedModel of \Illuminate\Database\Eloquent\Model
     * @template TDeclaringModel of \Illuminate\Database\Eloquent\Model
     * @template TPivotModel of \Illuminate\Database\Eloquent\Relations\Pivot = \Illuminate\Database\Eloquent\Relations\Pivot
     * @template TAccessor of string = 'pivot'
     *
     * @extends \Illuminate\Database\Eloquent\Relations\Relation<TRelatedModel, TDeclaringModel, \Illuminate\Database\Eloquent\Collection<int, TRelatedModel&object{TAccessor: TPivotModel}>>
     */
    class BelongsToMany extends Relation
    {
        /**
         * Specify the custom pivot model to use for the relationship.
         *
         * @template TNewPivotModel of \Illuminate\Database\Eloquent\Relations\Pivot
         *
         * @param  class-string<TNewPivotModel>  $class
         * @return $this
         *
         * @phpstan-this-out static<TRelatedModel, TDeclaringModel, TNewPivotModel, TAccessor>
         */
        public function using($class)
        {
        }

        /**
         * Specify the custom pivot accessor to use for the relationship.
         *
         * @template TNewAccessor of string
         *
         * @param  TNewAccessor  $accessor
         * @return $this
         *
         * @phpstan-this-out static<TRelatedModel, TDeclaringModel, TPivotModel, TNewAccessor>
         */
        public function as($accessor)
        {
        }

        /**
         * Execute the query and get the first result.
         *
         * @param  array  $columns
         * @return (TRelatedModel&object{TAccessor: TPivotModel})|null
         */
        public function first($columns = ['*'])
        {
        }
    }
}
