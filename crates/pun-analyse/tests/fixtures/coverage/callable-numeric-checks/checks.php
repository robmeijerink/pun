<?php

declare(strict_types=1);

namespace CallableNumericChecks;

final class Fin
{
    public function a(): void
    {
    }

    public static function s(): void
    {
    }
}

function named(): void
{
}

/**
 * @param array<int> $ints
 * @param \ArrayObject<int, int> $object
 */
function issue(array $ints, \ArrayObject $object): void
{
    if (is_callable($ints)) {
        echo 1;
    }
    if (is_callable('date')) {
        echo 2;
    }
    if (is_callable('nonexistentFunction')) {
        echo 3;
    }
    if (is_callable([$object, 'count'])) {
        echo 4;
    }
    if (is_numeric('blabla')) {
        echo 5;
    }
}

/**
 * @param class-string<Fin> $class
 * @param array{Fin, 'a'} $shape
 * @param array{Fin, 'zz'} $badShape
 * @param numeric-string $numeric
 */
function callables(
    string $s,
    mixed $m,
    array $a,
    callable $c,
    \Closure $closure,
    \stdClass $object,
    \DateTime $date,
    Fin $fin,
    string $class,
    array $shape,
    array $badShape,
    int $i,
    string $numeric,
): void {
    echo 0;
    // undecided
    if (is_callable($s)) {
        echo 1;
    }
    if (is_callable($m)) {
        echo 2;
    }
    if (is_callable($a)) {
        echo 3;
    }
    if (is_callable($object)) {
        echo 4;
    }
    if (is_callable([$date, 'nope'])) {
        echo 5;
    }
    if (is_callable([$s, 'zz'])) {
        echo 6;
    }
    if (is_callable([$fin, $s])) {
        echo 7;
    }
    // decided
    if (is_callable($c)) {
        echo 9;
    }
    if (is_callable($closure)) {
        echo 10;
    }
    if (is_callable([$date, 'format'])) {
        echo 11;
    }
    if (is_callable([$fin, 'a'])) {
        echo 12;
    }
    if (is_callable([$fin, 'zz'])) {
        echo 13;
    }
    if (is_callable([$class, 'zz'])) {
        echo 15;
    }
    if (is_callable([1, 'zz'])) {
        echo 16;
    }
    if (is_callable($shape)) {
        echo 17;
    }
    if (is_callable($badShape)) {
        echo 18;
    }
    if (is_callable('CallableNumericChecks\Fin::s')) {
        echo 19;
    }
    if (is_callable('CallableNumericChecks\named')) {
        echo 20;
    }
    if (is_callable(1)) {
        echo 21;
    }
    if (is_callable($i)) {
        echo 22;
    }
    $pair = [$fin, 'a'];
    if (is_callable($pair)) {
        echo 23;
    }
    if (is_callable($numeric)) {
        echo 24;
    }
}

/** @param numeric-string $numeric */
function numerics(int $i, float $f, string $s, mixed $m, array $a, int|string $u, string $numeric): void
{
    echo 0;
    if (is_numeric($i)) {
        echo 1;
    }
    if (is_numeric($f)) {
        echo 2;
    }
    if (is_numeric($s)) {
        echo 3;
    }
    if (is_numeric('12')) {
        echo 4;
    }
    if (is_numeric('1e3')) {
        echo 5;
    }
    if (is_numeric(' 1')) {
        echo 6;
    }
    if (is_numeric($m)) {
        echo 7;
    }
    if (is_numeric($a)) {
        echo 8;
    }
    if (is_numeric(null)) {
        echo 9;
    }
    if (is_numeric($u)) {
        echo 10;
    }
    if (is_numeric($numeric)) {
        echo 11;
    }
    if (is_numeric($s) && is_numeric($s)) {
        echo 12;
    }
}

/**
 * @param \Closure $closure
 * @param callable(): \Generator<int, int>|array<int> $source
 */
function unhinted($closure, $source): void
{
    if (is_callable($closure)) {
        echo 1;
    }
    if (is_array($source)) {
        return;
    }
    if (is_callable($source)) {
        echo 2;
    }
}
