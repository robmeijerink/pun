<?php

namespace DynVoid;

final class Foo
{
	/** @var 'doFoo'|'doQux' */
	public static $allVoid;

	/** @var 'doFoo'|'doBar' */
	public static $mixed;

	public function doFoo(): void
	{
	}

	public function doQux(): void
	{
	}

	public function doBar(): int
	{
		return 1;
	}

	public function test(): void
	{
		echo $this->{self::$allVoid}();
		echo $this->{self::$mixed}();
		$name = rand(0, 1) ? 'doFoo' : 'doQux';
		echo $this->$name();
		$other = rand(0, 1) ? 'doFoo' : 'doBar';
		echo $this->$other();
		$one = 'doFoo';
		echo $this->$one();
	}
}
