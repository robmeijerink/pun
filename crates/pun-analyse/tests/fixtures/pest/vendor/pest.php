<?php

// The declarations of pestphp/pest 4.1.0 and phpunit/phpunit 12 that the fixture uses, trimmed to their signatures.

namespace PHPUnit\Framework {
    abstract class TestCase
    {
        public function assertTrue(mixed $condition): void
        {
        }
    }
}

namespace Pest\PendingCalls {
    /**
     * @mixin \PHPUnit\Framework\TestCase
     */
    final class TestCall
    {
    }

    final class BeforeEachCall
    {
    }

    final class UsesCall
    {
    }
}

namespace Pest\Support {
    final class HigherOrderTapProxy
    {
    }
}

namespace Pest {
    use Closure;

    final class Configuration
    {
        public function extend(string ...$classAndTraits): self
        {
            return $this;
        }

        public function use(string ...$classAndTraits): self
        {
            return $this;
        }

        public function beforeEach(Closure $hook): self
        {
            return $this;
        }

        public function in(string ...$targets): self
        {
            return $this;
        }
    }
}

namespace {
    use Pest\Configuration;
    use Pest\PendingCalls\BeforeEachCall;
    use Pest\PendingCalls\TestCall;
    use Pest\PendingCalls\UsesCall;
    use Pest\Support\HigherOrderTapProxy;

    function pest(): Configuration
    {
        return new Configuration();
    }

    /**
     * @param-closure-this TestCall  $closure
     */
    function beforeEach(?Closure $closure = null): BeforeEachCall
    {
        return new BeforeEachCall();
    }

    /**
     * @param-closure-this TestCall  $closure
     *
     * @return ($description is string ? TestCall : HigherOrderTapProxy|TestCall)
     */
    function test(?string $description = null, ?Closure $closure = null): HigherOrderTapProxy|TestCall
    {
        return new TestCall();
    }

    /**
     * @param-closure-this TestCall  $closure
     */
    function it(string $description, ?Closure $closure = null): TestCall
    {
        return new TestCall();
    }

    function uses(string ...$classAndTraits): UsesCall
    {
        return new UsesCall();
    }
}
