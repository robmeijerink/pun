<?php

// The framework helpers the probe reaches.

namespace {
    /**
     * @param  mixed  $boolean
     * @param  int  $code
     */
    function abort_unless($boolean, $code): void {}

    /**
     * @template TValue
     * @template TException of \Throwable
     *
     * @param  TValue  $condition
     * @param  TException|string  $exception
     * @return ($condition is false ? never : ($condition is non-empty-mixed ? TValue : never))
     *
     * @throws TException
     */
    function throw_unless($condition, $exception = 'RuntimeException') {}
}
