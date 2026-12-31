<?php

namespace Tests;

abstract class SigningTestCase extends \PHPUnit\Framework\TestCase
{
    public function signIn(): void
    {
        $this->addToAssertionCount(1);
    }
}
