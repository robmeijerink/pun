<?php

namespace App;

$total = 1;

$byReference = function () use (&$total) {
    return (int) $total;
};

$byValue = function () use ($total) {
    return (int) $total;
};

function bump(int &$count): void
{
    echo (int) $count;
}

function plain(int $count, string $name): void
{
    echo (int) $count;
    $read = function () use (&$name) {
        return (string) $name;
    };
    $copy = function () use ($count) {
        return (int) $count;
    };
}
-----
<?php

namespace App;

$total = 1;

$byReference = function () use (&$total) {
    return (int) $total;
};

$byValue = function () use ($total) {
    return $total;
};

function bump(int &$count): void
{
    echo (int) $count;
}

function plain(int $count, string $name): void
{
    echo $count;
    $read = function () use (&$name) {
        return (string) $name;
    };
    $copy = function () use ($count) {
        return $count;
    };
}
