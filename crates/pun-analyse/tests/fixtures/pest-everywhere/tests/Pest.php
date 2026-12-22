<?php

use Tests\MakesBoxes;
use Tests\TestCase;

pest()->extend(TestCase::class)->use(MakesBoxes::class)->beforeEach(function (): void {
});

pest()->extend(Tests\NarrowTestCase::class)->in('Nested');
