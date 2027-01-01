<?php

namespace SealedSubtraction;

use function PHPStan\dumpType;

/** @phpstan-sealed A|B|C */
class S {}
class A extends S {}
final class B extends S {}
final class C extends S {}
final class AA extends A {}

/** @phpstan-sealed D|E|F */
abstract class P {}
final class D extends P {}
final class E extends P {}
class F extends P {}
final class FF extends F {}

/** @phpstan-sealed X|Y|Z */
interface I {}
final class X implements I {}
final class Y implements I {}
final class Z implements I {}

/** @phpstan-sealed G|H */
abstract class Pair {}
final class G extends Pair {}
final class H extends Pair {}

class Holder
{
	public S $s;
}

function concrete(S $x): void
{
	echo 'checked';
	if ($x instanceof A) {
		return;
	}
	dumpType($x);
	if ($x instanceof AA) {
		echo 'never';
	}
	if ($x instanceof B) {
		return;
	}
	dumpType($x);
	if ($x instanceof C) {
		return;
	}
	dumpType($x);
}

function subclassOfAllowed(S $x): void
{
	echo 'checked';
	if ($x instanceof AA) {
		return;
	}
	dumpType($x);
	if ($x instanceof A) {
		return;
	}
	dumpType($x);
}

function branches(?S $x): void
{
	echo 'checked';
	if (!$x instanceof B) {
		dumpType($x);
	} else {
		dumpType($x);
	}
	dumpType($x);
	dumpType($x instanceof A ? 1 : $x);
}

function property(Holder $h): void
{
	if ($h->s instanceof C) {
		return;
	}
	dumpType($h->s);
}

function abstractThree(P $x): void
{
	echo 'checked';
	if ($x instanceof D) {
		return;
	}
	dumpType($x);
	if ($x instanceof FF) {
		return;
	}
	dumpType($x);
	if ($x instanceof E) {
		return;
	}
	dumpType($x);
	if ($x instanceof F) {
		return;
	}
	dumpType($x);
}

function interfaceThree(I $x): void
{
	echo 'checked';
	if ($x instanceof X) {
		return;
	}
	dumpType($x);
	if ($x instanceof Y) {
		return;
	}
	dumpType($x);
}

function abstractTwo(Pair $x): void
{
	echo 'checked';
	if ($x instanceof G) {
		return;
	}
	dumpType($x);
}

function mixedUnion(S|P $x): void
{
	if ($x instanceof A || $x instanceof D) {
		return;
	}
	dumpType($x);
	if (is_a($x, B::class)) {
		return;
	}
	dumpType($x);
}

function takesA(A $a): void
{
	echo get_class($a);
}

function afterwards(S $x): void
{
	if ($x instanceof A) {
		return;
	}
	takesA($x);
}
