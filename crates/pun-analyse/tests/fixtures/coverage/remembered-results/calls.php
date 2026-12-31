<?php

declare(strict_types=1);

namespace RememberedResults;

enum Period
{
	case All;
}

final class Org
{
	public string $name = '';
}

final class User
{
	public ?Org $org = null;

	public int $plays = 0;
}

final class Request
{
	public const int LIMIT = 10;

	public function user(): User
	{
		return new User();
	}

	/** @phpstan-impure */
	public function fresh(): User
	{
		echo 'fresh';

		return new User();
	}

	public function find(mixed $key): ?User
	{
		return rand() > 0 ? new User() : null;
	}

	public static function current(): User
	{
		return new User();
	}

	public function self(): Request
	{
		return $this;
	}
}

function auth(): Request
{
	return new Request();
}

function constants(Request $request): void
{
	echo 1;
	assert($request->find(Period::All) !== null);
	\PHPStan\dumpType($request->find(Period::All));
	assert($request->find(Request::LIMIT) !== null);
	\PHPStan\dumpType($request->find(Request::LIMIT));
	assert($request->find(\PHP_EOL) !== null);
	\PHPStan\dumpType($request->find(\PHP_EOL));
	assert($request->find(true) !== null);
	\PHPStan\dumpType($request->find(true));
	assert($request->find(false) !== null);
	\PHPStan\dumpType($request->find(false));
	assert($request->find(null) !== null);
	\PHPStan\dumpType($request->find(null));
	assert($request->find(-1.5) !== null);
	\PHPStan\dumpType($request->find(-1.5));
	\PHPStan\dumpType($request->find(1.5));
}

function read(Request $request): void
{
	if ($request->user()->org !== null) {
		echo $request->user()->org->name;
	}
	assert($request->user()->plays === 1);
	\PHPStan\dumpType($request->user()->plays);
	\PHPStan\dumpType(auth()->user()->org);
	assert(auth()->user()->org !== null);
	\PHPStan\dumpType(auth()->user()->org);
	assert(Request::current()->org !== null);
	\PHPStan\dumpType(Request::current()->org);
}

function impureCall(Request $request): void
{
	echo 1;
	assert($request->fresh()->org !== null);
	\PHPStan\dumpType($request->fresh()->org);
	assert($request->user()->org !== null);
	$request->fresh();
	\PHPStan\dumpType($request->user()->org);
}

function written(Request $request, Request $other): void
{
	echo 1;
	assert($request->user()->org !== null);
	$request = $other;
	\PHPStan\dumpType($request->user()->org);
	$request->user()->org = new Org();
	\PHPStan\dumpType($request->user()->org);
	$request->user()->org = null;
	\PHPStan\dumpType($request->user()->org);
	$key = 1;
	assert($other->find($key)?->org !== null);
	\PHPStan\dumpType($other->find($key)->org);
	$key = 2;
	\PHPStan\dumpType($other->find($key)?->org);
}

function loop(Request $request): void
{
	echo 1;
	for ($i = 0; $i < 3; $i++) {
		if ($request->user()->org === null) {
			continue;
		}
		\PHPStan\dumpType($request->user()->org);
	}
	\PHPStan\dumpType($request->user()->org);
}

function chains(Request $request): void
{
	echo 1;
	if ($request->self()->find(1) !== null) {
		echo $request->self()->find(1)->plays;
	}
	if ($request->self()->self()->user()->org !== null) {
		echo $request->self()->self()->user()->org->name;
	}
	if (auth()->self()->find(1)?->org !== null) {
		echo auth()->self()->find(1)->org->name;
	}
	if ($request->fresh()->org !== null) {
		echo $request->fresh()->org->name;
	}
	assert($request->self()->find(3) !== null);
	\PHPStan\dumpType($request->self()->find(3));
	$request->fresh();
	\PHPStan\dumpType($request->self()->find(3));
}

class Checks
{
	/**
	 * @template T
	 * @param T $expected
	 * @phpstan-assert =T $actual
	 */
	public static function same(mixed $expected, mixed $actual): void
	{
		if ($expected !== $actual) {
			throw new \Exception('different');
		}
	}
}

final class Subject extends Checks
{
	public function __construct(private Request $request)
	{
	}

	public function assertedByAStaticMethod(): void
	{
		echo 1;
		self::same(1, $this->request->user()->plays);
		\PHPStan\dumpType($this->request->user()->plays);
		self::same(2, 2);
		\PHPStan\dumpType($this->request->user()->plays);
	}

	public function theCallItselfIsForgotten(): void
	{
		echo 1;
		assert($this->request->find(1) !== null);
		\PHPStan\dumpType($this->request->find(1));
		self::same(2, 2);
		\PHPStan\dumpType($this->request->find(1));
	}

	public function throughAnImpureCall(): void
	{
		echo 1;
		self::same(1, $this->request->fresh()->plays);
		\PHPStan\dumpType($this->request->fresh()->plays);
	}
}
