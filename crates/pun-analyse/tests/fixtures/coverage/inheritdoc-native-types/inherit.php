<?php declare(strict_types = 1);

namespace InheritDocNativeTypes;

use function PHPStan\dumpType;

class Request
{
	public function has(string $key): bool
	{
		return $key !== '';
	}
}

class Base
{
	public function label(): string
	{
		return '';
	}

	/** @return non-empty-string */
	public function documented(): string
	{
		return 'a';
	}

	public function handle(Request $request): void
	{
		echo $request->has('a');
	}

	/** @param non-empty-string $name */
	public function greet(string $name): void
	{
		echo $name;
	}
}

final class Child extends Base
{
	/** @inheritdoc */
	public function label()
	{
		return 'x';
	}

	/** @inheritdoc */
	public function documented()
	{
		return 'x';
	}

	/** @inheritdoc */
	public function handle($request): void
	{
		dumpType($request);
		echo $request->has('b');
	}

	/** @inheritdoc */
	public function greet($name): void
	{
		dumpType($name);
	}
}

function read(Child $child): void
{
	dumpType($child->label());
	dumpType($child->documented());
}
