<?php

namespace App;

use stdClass;

function byReference(stdClass $item): void
{
    if ($item instanceof stdClass) {
        echo 1;
    }

    $read = function () use (&$item): void {
        if ($item instanceof stdClass) {
            echo 2;
        }

        if ($item instanceof stdClass && rand(0, 1) === 1) {
            echo 3;
        }

        if (! $item instanceof stdClass) {
            echo 4;
        }
    };
}

function byValue(stdClass $item): void
{
    $read = function () use ($item): void {
        if ($item instanceof stdClass) {
            echo 5;
        }
    };
}

function byReferenceParameter(stdClass &$item): void
{
    if ($item instanceof stdClass) {
        echo 6;
    }
}
-----
<?php

namespace App;

use stdClass;

function byReference(stdClass $item): void
{
    echo 1;

    $read = function () use (&$item): void {
        if ($item instanceof stdClass) {
            echo 2;
        }

        if ($item instanceof stdClass && rand(0, 1) === 1) {
            echo 3;
        }

        if (! $item instanceof stdClass) {
            echo 4;
        }
    };
}

function byValue(stdClass $item): void
{
    $read = function () use ($item): void {
        echo 5;
    };
}

function byReferenceParameter(stdClass &$item): void
{
    if ($item instanceof stdClass) {
        echo 6;
    }
}
