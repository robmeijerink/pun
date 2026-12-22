<?php

use Tests\TestCase;

pest()->extend(TestCase::class)->in('Feature');

pest()->extend(Tests\NarrowTestCase::class)->in('Feature/Narrow');
