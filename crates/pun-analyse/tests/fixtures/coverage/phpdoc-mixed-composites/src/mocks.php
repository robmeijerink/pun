<?php declare(strict_types = 1);

namespace PhpdocMixedComposites;

use FakeMockery\Mockery;

final class Song {}

function mocks(): void
{
    \PHPStan\dumpType(Mockery::mock(Song::class));
    \PHPStan\dumpType(Mockery::native(...));
}
