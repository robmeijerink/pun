<?php

// The framework declarations the probe reaches.

namespace Illuminate\Support {
    abstract class ServiceProvider
    {
        /** @var \Illuminate\Foundation\Application */
        protected $app;
    }
}

namespace Illuminate\Support\Facades {
    abstract class Facade
    {
        /**
         * @param  string  $method
         * @param  array<mixed>  $args
         * @return mixed
         */
        public static function __callStatic($method, $args) {}
    }
}

namespace Illuminate\Foundation {
    class Application
    {
        /** @return void */
        public function bind(string $abstract, mixed $concrete = null) {}

        /** @return void */
        public function singleton(string $abstract, mixed $concrete = null) {}

        /** @return void */
        public function scoped(string $abstract, mixed $concrete = null) {}

        /** @return mixed */
        public function make(string $abstract) {}
    }
}

namespace {
    /** @return mixed */
    function app(?string $abstract = null) {}

    /** @return mixed */
    function resolve(string $name) {}
}
