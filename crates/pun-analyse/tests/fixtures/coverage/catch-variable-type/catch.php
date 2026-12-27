<?php

declare(strict_types=1);

namespace CatchVariableType;

interface SomeInterface {}
interface ExtendsThrowable extends \Throwable {}
class NotAnException {}
final class FinalNot {}
enum Suit
{
    case Hearts;
}

function maybe(): void {}

function takesThrowable(\Throwable $e): void {}

function chain(): void
{
    try {
        maybe();
    } catch (\RuntimeException $e) {
        \PHPStan\dumpType($e);
    } catch (\Exception $e) {
        \PHPStan\dumpType($e);
    } catch (SomeInterface|\LogicException $e) {
        \PHPStan\dumpType($e);
        takesThrowable($e);
    } catch (FinalNot $e) {
        \PHPStan\dumpType($e);
    } catch (\Throwable $e) {
        \PHPStan\dumpType($e);
    }
}

function interfaces(): void
{
    try {
        maybe();
    } catch (SomeInterface $e) {
        \PHPStan\dumpType($e);
        takesThrowable($e);
    } catch (\InvalidArgumentException|\Error $e) {
        \PHPStan\dumpType($e);
    } catch (NotAnException|SomeInterface $e) {
        \PHPStan\dumpType($e);
    } catch (ExtendsThrowable|SomeInterface $e) {
        \PHPStan\dumpType($e);
    }
}

function caughtAbove(): void
{
    try {
        maybe();
    } catch (\Throwable $e) {
        \PHPStan\dumpType($e);
    } catch (\InvalidArgumentException $e) {
        \PHPStan\dumpType($e);
    }
}

function invalid(): void
{
    try {
        maybe();
    } catch (Missing $e) {
        \PHPStan\dumpType($e);
    } catch (Suit $e) {
        \PHPStan\dumpType($e);
    }
}

/**
 * @param \Throwable&SomeInterface $both
 */
function narrowed(\Throwable $t, \DateTimeInterface $d, \Exception $e, $both): int
{
    if (!$t instanceof \Exception) {
        \PHPStan\dumpType($t);
    }
    if (!$t instanceof \Error) {
        \PHPStan\dumpType($t);
    }
    if (!$d instanceof \DateTime) {
        \PHPStan\dumpType($d);
    }
    if (!$e instanceof \RuntimeException) {
        \PHPStan\dumpType($e);
    }
    if (!$both instanceof \Exception) {
        \PHPStan\dumpType($both);
    }

    return 1;
}

function caughtUnknownClass(): void
{
    try {
        maybe();
    } catch (Missing $e) {
        \PHPStan\dumpType($e->getMessage());
        \PHPStan\dumpType($e->getPrevious());
        takesThrowable($e);
        $e->unknown();
    }
}
