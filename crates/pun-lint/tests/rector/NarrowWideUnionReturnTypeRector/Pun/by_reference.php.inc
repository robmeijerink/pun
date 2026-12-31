<?php

namespace App;

function siblings(): void
{
    $value = 1;

    $byValue = function () use ($value): int|string {
        return $value;
    };

    $byReference = function () use (&$value): int|string {
        return $value;
    };

    $oneReturn = function (bool $flag) use (&$value): int|string {
        if ($flag) {
            return 2;
        }

        return $value;
    };

    $notReturned = function () use (&$value): int|string {
        $value = 'a';

        return 3;
    };
}

function byReferenceParameter(int &$value): int|string
{
    return $value;
}

function assigned(): int|string
{
    $value = 1;

    return $value;
}
-----
<?php

namespace App;

function siblings(): void
{
    $value = 1;

    $byValue = function () use ($value): int {
        return $value;
    };

    $byReference = function () use (&$value): int|string {
        return $value;
    };

    $oneReturn = function (bool $flag) use (&$value): int|string {
        if ($flag) {
            return 2;
        }

        return $value;
    };

    $notReturned = function () use (&$value): int {
        $value = 'a';

        return 3;
    };
}

function byReferenceParameter(int &$value): int|string
{
    return $value;
}

function assigned(): int
{
    $value = 1;

    return $value;
}
