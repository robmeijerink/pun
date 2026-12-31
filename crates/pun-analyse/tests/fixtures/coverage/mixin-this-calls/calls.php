<?php declare(strict_types = 1);

namespace MixinThisCalls;

class Query
{
	public function limit(int $n): self
	{
		return $this;
	}

	public static function make(int $n): void
	{
	}
}

/** @mixin Query */
class Base
{
	/** @param array<mixed> $args */
	public function __call(string $name, array $args): mixed
	{
		return null;
	}
}

class Sub extends Base
{
	public function a(string $s): void
	{
		$this->limit($s);
		$this->make($s);
		$this->limit(1);
		$this->limit();
		$this->LIMIT(1);
		echo count([fn () => $this->limit($s)]);
	}
}

trait Limits
{
	public function fromTrait(string $s): void
	{
		echo count([$this->limit($s)]);
	}
}

final class Traited extends Base
{
	use Limits;
}

// only `__call` answers
class Magic
{
	/** @param array<mixed> $args */
	public function __call(string $name, array $args): mixed
	{
		return null;
	}

	public function a(string $s): void
	{
		$this->anything($s);
	}
}

function outside(Sub $sub, string $s): void
{
	$sub->limit($s);
}
