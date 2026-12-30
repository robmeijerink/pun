<?php

// The Laravel classes app/Probe.php uses, reduced to the signatures Pun reads.

namespace Illuminate\Database\Query {
    class Builder {}
}

namespace Illuminate\Database\Eloquent {
    use Illuminate\Database\Eloquent\Relations\HasMany;
    use Illuminate\Database\Eloquent\Relations\MorphTo;

    abstract class Model
    {
        /** @return Builder<static> */
        public static function query() {}

        /**
         * @template TRelatedModel of Model
         * @param class-string<TRelatedModel> $related
         * @return HasMany<TRelatedModel, $this>
         */
        public function hasMany($related, $foreignKey = null, $localKey = null) {}

        /** @return MorphTo<Model, $this> */
        public function morphTo($name = null, $type = null, $id = null, $ownerKey = null) {}

        public function __call($method, $parameters) {}

        public static function __callStatic($method, $parameters) {}
    }

    /**
     * @template TModel of Model
     * @mixin \Illuminate\Database\Query\Builder
     */
    class Builder
    {
        /** @use Concerns\QueriesRelationships<TModel> */
        use Concerns\QueriesRelationships;

        public function __call($method, $parameters) {}
    }
}

namespace Illuminate\Database\Eloquent\Concerns {
    /** @template TModel of \Illuminate\Database\Eloquent\Model */
    trait QueriesRelationships
    {
        public function hasMorph($relation, $types, $operator = '>=', $count = 1, $boolean = 'and', ?\Closure $callback = null) {}

        public function doesntHaveMorph($relation, $types, $boolean = 'and', ?\Closure $callback = null) {}

        public function whereHasMorph($relation, $types, ?\Closure $callback = null, $operator = '>=', $count = 1) {}

        public function orWhereHasMorph($relation, $types, ?\Closure $callback = null, $operator = '>=', $count = 1) {}

        public function whereDoesntHaveMorph($relation, $types, ?\Closure $callback = null) {}

        public function orWhereDoesntHaveMorph($relation, $types, ?\Closure $callback = null) {}

        public function whereMorphRelation($relation, $types, $column, $operator = null, $value = null) {}

        public function orWhereMorphRelation($relation, $types, $column, $operator = null, $value = null) {}

        public function whereMorphDoesntHaveRelation($relation, $types, $column, $operator = null, $value = null) {}

        public function orWhereMorphDoesntHaveRelation($relation, $types, $column, $operator = null, $value = null) {}
    }
}

namespace Illuminate\Database\Eloquent\Relations {
    use Illuminate\Database\Eloquent\Builder;

    /**
     * @template TRelatedModel of \Illuminate\Database\Eloquent\Model
     * @template TDeclaringModel of \Illuminate\Database\Eloquent\Model
     * @template TResult
     * @mixin \Illuminate\Database\Eloquent\Builder<TRelatedModel>
     */
    abstract class Relation
    {
        public function __call($method, $parameters) {}
    }

    /**
     * @template TRelatedModel of \Illuminate\Database\Eloquent\Model
     * @template TDeclaringModel of \Illuminate\Database\Eloquent\Model
     * @extends Relation<TRelatedModel, TDeclaringModel, \Illuminate\Database\Eloquent\Collection<int, TRelatedModel>>
     */
    class HasMany extends Relation {}

    /**
     * @template TRelatedModel of \Illuminate\Database\Eloquent\Model
     * @template TDeclaringModel of \Illuminate\Database\Eloquent\Model
     * @extends Relation<TRelatedModel, TDeclaringModel, ?TRelatedModel>
     */
    class MorphTo extends Relation {}
}
