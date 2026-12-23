<?php

// The expectation classes of pestphp/pest 5.3.4 and its pest-plugin-arch that the fixture uses, trimmed to their
// signatures.

namespace Pest {
    /**
     * @template TValue
     *
     * @property \Pest\Expectations\OppositeExpectation $not Creates the opposite expectation.
     * @property \Pest\Expectations\EachExpectation $each Creates an expectation on each element on the traversable value.
     *
     * @mixin Mixins\Expectation<TValue>
     */
    final class Expectation
    {
        /**
         * @param  TValue  $value
         */
        public function __construct(public mixed $value)
        {
        }

        /**
         * @template TAndValue
         *
         * @param  TAndValue  $value
         * @return self<TAndValue>
         */
        public function and(mixed $value): Expectation
        {
            return new self($value);
        }

        public function toUseStrictTypes(): \Pest\Arch\Contracts\ArchExpectation
        {
            throw new \Exception();
        }

        /**
         * @param  array<int, mixed>  $parameters
         * @return Expectation<TValue>
         */
        public function __call(string $method, array $parameters): Expectation
        {
            return $this;
        }

        public function __get(string $name): mixed
        {
            return null;
        }
    }
}

namespace Pest\Arch\Contracts {
    use Pest\Expectation;

    /**
     * @mixin Expectation<string>
     */
    interface ArchExpectation
    {
        /**
         * @param  array<int, string>|string  $targetsOrDependencies
         */
        public function ignoring(array|string $targetsOrDependencies): self;
    }
}

namespace Pest\Mixins {
    /**
     * @template TValue
     *
     * @mixin \Pest\Expectation<TValue>
     */
    final class Expectation
    {
        /**
         * @param  TValue  $value
         */
        public function __construct(public mixed $value)
        {
        }

        /**
         * @return self<TValue>
         */
        public function toBe(mixed $expected, string $message = ''): self
        {
            return $this;
        }

        /**
         * @return self<TValue>
         */
        public function toContain(mixed ...$needles): self
        {
            return $this;
        }

        /**
         * @return self<TValue>
         */
        public function toHaveCount(int $count, string $message = ''): self
        {
            return $this;
        }
    }
}

namespace Pest\Expectations {
    use Pest\Expectation;

    /**
     * @template TValue
     *
     * @mixin Expectation<TValue>
     */
    final readonly class OppositeExpectation
    {
        /**
         * @param  array<int, mixed>  $arguments
         * @return Expectation<TValue>|Expectation<mixed>|never
         */
        public function __call(string $name, array $arguments): Expectation
        {
            throw new \Exception();
        }

        /**
         * @return Expectation<TValue>|Expectation<mixed>|never
         */
        public function __get(string $name): Expectation
        {
            throw new \Exception();
        }
    }

    /**
     * @template TValue
     *
     * @mixin Expectation<TValue>
     */
    final class EachExpectation
    {
        /**
         * @param  array<int|string, mixed>  $arguments
         * @return self<TValue>
         */
        public function __call(string $name, array $arguments): self
        {
            return $this;
        }

        /**
         * @return self<TValue>
         */
        public function __get(string $name): self
        {
            return $this;
        }
    }

    /**
     * @template TOriginalValue
     * @template TValue
     *
     * @mixin Expectation<TOriginalValue>
     */
    final class HigherOrderExpectation
    {
        /**
         * @return self<TOriginalValue, TValue>
         */
        public function not(): self
        {
            return $this;
        }

        /**
         * @template TExpectValue
         *
         * @param  TExpectValue  $value
         * @return Expectation<TExpectValue>
         */
        public function and(mixed $value): Expectation
        {
            return new Expectation($value);
        }

        /**
         * @return self<TOriginalValue, array<int|string, mixed>|bool|float|int|string|null>
         */
        public function json(): self
        {
            return $this;
        }

        /**
         * @param  array<int, mixed>  $arguments
         * @return self<TOriginalValue, mixed>
         */
        public function __call(string $name, array $arguments): self
        {
            return $this;
        }

        /**
         * @return self<TOriginalValue, mixed>
         */
        public function __get(string $name): self
        {
            return $this;
        }
    }
}

namespace {
    use Pest\Expectation;

    /**
     * @template TValue
     *
     * @param  TValue|null  $value
     * @return Expectation<TValue|null>
     */
    function expect(mixed $value = null): Expectation
    {
        return new Expectation($value);
    }
}
