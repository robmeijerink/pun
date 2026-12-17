<?php

declare(strict_types=1);

namespace PunHttpMixins;

use Illuminate\Http\Client\Factory;

use function PHPStan\Testing\assertType;

final class Target
{
    /** @return $this */
    public function fluent(): static
    {
        return $this;
    }
}

/** @mixin Target */
final class Carrier
{
    /** @param list<mixed> $arguments */
    public function __call(string $method, array $arguments): mixed
    {
        return null;
    }
}

function calls(Factory $http, Carrier $carrier): void
{
    assertType('Illuminate\Http\Client\PendingRequest', $http->acceptJson());
    assertType('Illuminate\Http\Client\PendingRequest', $http->acceptJson()->asJson()->timeout(10));
    assertType('Illuminate\Http\Client\Factory', $http->fake());
    assertType('PunHttpMixins\Target', $carrier->fluent());
}
