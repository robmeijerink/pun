<?php declare(strict_types=1);

class T
{
    public static function ok(): bool { return true; }
    public function inst(): bool { return true; }
}

final class F
{
    public static function ok(): bool { return true; }
}

class U
{
    public static function ok(): bool { return true; }
}

/**
 * @template X of T
 * @param class-string<X> $x
 */
function f(string $x): void
{
    call_user_func([$x, 'ok']);
    call_user_func([$x, 'inst']);
    call_user_func([$x, 'missing']);
}

/**
 * @template X of T
 * @param X $object
 */
function obj(T $object): void
{
    call_user_func([$object, 'ok']);
    call_user_func([$object, 'inst']);
    call_user_func([$object, 'missing']);
}

/**
 * @template X
 * @param class-string<X> $x
 */
function unbounded(string $x): void
{
    call_user_func([$x, 'ok']);
}

/**
 * @template X
 * @param X $o
 */
function unboundedObj($o): void
{
    call_user_func([$o, 'ok']);
}

/**
 * @template X of T|U
 * @param class-string<X> $x
 */
function unionBound(string $x): void
{
    call_user_func([$x, 'ok']);
}

/**
 * @template X of T|U
 * @param X $o
 */
function unionBoundObj(object $o): void
{
    call_user_func([$o, 'ok']);
}

/**
 * @template X of F
 * @param class-string<X> $x
 */
function finalBound(string $x): void
{
    call_user_func([$x, 'ok']);
    call_user_func([$x, 'missing']);
}

/**
 * @template X of object
 * @param class-string<X> $x
 */
function objectBound(string $x): void
{
    call_user_func([$x, 'ok']);
}
