<?php

namespace DateIntervalFormat;

use function PHPStan\Testing\assertType;

function test(\DateInterval $i, \DateTime $a, \DateTimeImmutable $b): void
{
	$d = (new \DateTimeImmutable('now'))->diff(new \DateTimeImmutable('now'));
	assertType('DateInterval&object{days: int}', $d);
	assertType('DateInterval&object{days: int}', $a->diff($b));
	assertType('DateInterval&object{days: int}', date_diff($a, $b));
	assertType('lowercase-string&non-empty-string&numeric-string&uppercase-string', $d->format('%a'));
	assertType('lowercase-string&non-empty-string', $i->format('%a'));
	assertType('lowercase-string&non-falsy-string&uppercase-string', $i->format('%H:%I'));
	assertType('lowercase-string&non-falsy-string', $i->format('%R%d days'));
	assertType('lowercase-string&non-empty-string&numeric-string&uppercase-string', date_interval_format($d, '%y'));
	assertType('lowercase-string&non-falsy-string&uppercase-string', $i->format('%%'));
	assertType('lowercase-string&non-falsy-string', $i->format('abc'));
	assertType('lowercase-string&non-falsy-string&numeric-string&uppercase-string', $i->format('%F'));
	assertType('lowercase-string&non-falsy-string', $i->format('%q'));
	assertType('lowercase-string&non-empty-string&numeric-string&uppercase-string', $i->format('%r0%'));

	$minutes = $d->format('%a') * 60;
}

/** @param non-empty-string $format */
function unknownFormat(\DateInterval $i, string $format, string $any): void
{
	assertType('non-empty-string', $i->format($format));
	assertType('string', $i->format($any));
}

class Interval extends \DateInterval
{
	public function totalDays(): float
	{
		return 1.0;
	}
}

trait Difference
{
	/** @return Interval */
	#[\ReturnTypeWillChange]
	public function diff(\DateTimeInterface $targetObject, bool $absolute = false)
	{
		return new Interval('P1D');
	}
}

class NativeInterval extends \DateTime
{
	#[\ReturnTypeWillChange]
	public function diff(\DateTimeInterface $targetObject, bool $absolute = false): Interval
	{
		return new Interval('P1D');
	}
}

class TraitInterval extends \DateTimeImmutable
{
	use Difference;
}

class Inherited extends \DateTimeImmutable
{
}

/** An override keeps the interval it declares, as Carbon's does. */
function overrides(NativeInterval $a, TraitInterval $b, Inherited $c, \DateTimeInterface $i): void
{
	assertType('DateIntervalFormat\Interval', $a->diff($i));
	assertType('float', $a->diff($i)->totalDays());
	assertType('DateIntervalFormat\Interval', $b->diff($i));
	assertType('float', $b->diff($i)->totalDays());
	assertType('DateInterval&object{days: int}', $c->diff($i));
}
