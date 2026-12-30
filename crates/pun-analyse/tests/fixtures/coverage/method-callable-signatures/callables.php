<?php declare(strict_types = 1);

namespace MethodCallableSignatures;

class Factory
{
	public static function a(): void { echo 'A'; }
	public function i(): void { echo 'I'; }
	public static function count(int $n): int { return $n; }
}

class Constants
{
	/** @var callable():void */
	const ONE = [Factory::class, 'a'];

	/** @var callable */
	const PLAIN = [Factory::class, 'a'];

	/** @var array<string, callable():void> */
	const MAP = ['a' => [Factory::class, 'a']];

	/** @var callable():void */
	const INST = [Factory::class, 'i'];

	/** @var callable():int */
	const WRONG = [Factory::class, 'a'];
}

/** @param callable(int): int $counter */
function takesCounter(callable $counter): void {}

/** @param callable(): string $producer */
function takesProducer(callable $producer): void {}

function calls(): void
{
	takesCounter([Factory::class, 'count']);
	takesCounter('MethodCallableSignatures\Factory::count');
	takesProducer([Factory::class, 'count']);
	takesProducer('MethodCallableSignatures\Factory::count');
}
