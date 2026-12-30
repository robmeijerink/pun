<?php

// The framework declarations the probe reaches.

namespace Illuminate\Support {
    abstract class ServiceProvider
    {
    }
}

namespace Illuminate\Support\Traits {
    trait Macroable
    {
        /**
         * @param  string  $name
         * @param  object|callable  $macro
         * @return void
         */
        public static function macro($name, $macro) {}

        /**
         * @param  string  $method
         * @param  array<mixed>  $parameters
         * @return mixed
         */
        public function __call($method, $parameters) {}
    }
}

namespace PHPUnit\Framework {
    abstract class TestCase
    {
        protected function setUp(): void {}
    }
}
