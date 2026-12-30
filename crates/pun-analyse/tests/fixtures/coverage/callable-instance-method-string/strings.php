<?php

namespace CallableInstanceMethodString;

class Foo
{
	public function method(): int { return 1; }
	public static function stat(): int { return 1; }
}

function test(): void
{
	$method = Foo::class . '::method';
	$method();

	$stat = Foo::class . '::stat';
	$stat();
}
