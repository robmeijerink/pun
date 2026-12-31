<?php

pest()->extend(Tests\SigningTestCase::class)->use(Tests\SignsOut::class)->in('Feature');
