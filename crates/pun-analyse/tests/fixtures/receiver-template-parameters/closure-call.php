<?php

namespace ClosureCall;

$newThis = new class {};
$thing = new class {};

$predicate = function (object $thing): bool { return true; };
$predicate->call();
$predicate->call($newThis);
$predicate->call(42);
$predicate->call($newThis, 42);
$predicate->call(42, $thing);
$predicate->call($newThis, $thing, 42);
$result = $predicate->call($newThis, $thing);

$operation = function (object $thing): void {};
$voidResult = $operation->call($newThis, $thing);

$byRef = function (int &$x): void {};
$byRef->call($newThis, 1);
$n = 1;
$byRef->call($newThis, $n);

$optional = function (int $a, string $b = 'x'): int { return $a; };
$optional->call($newThis, 1);
$optional->call($newThis, 1, 'y');
$optional->call($newThis, 1, 2);
$optional->call($newThis, 1, 'y', 3);

$variadic = function (int ...$xs): int { return 0; };
$variadic->call($newThis);
$variadic->call($newThis, 1, 2, 3);
$variadic->call($newThis, 1, 'a');

$arrow = fn (int $a): int => $a;
$arrow->call($newThis, 'a');
$arrow->call($newThis, 1);

function plain(\Closure $c, object $o): void
{
    $c->call($o);
    $c->call($o, 1, 'a');
    $c->call();
}
