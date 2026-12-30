<?php

namespace PhpDocVoidOverNative;

class Terminator
{
	/**
	 * @return void
	 */
	public function terminate(): bool
	{
		return true;
	}

	/**
	 * @return void
	 */
	public function maybe(): ?int
	{
		return null;
	}

	/**
	 * @return void
	 */
	public function nothing(): void
	{
	}

	public function use(): void
	{
		\PHPStan\dumpType($this->terminate());
		if ($this->terminate()) {
			echo 'done';
		}
		\PHPStan\dumpType($this->maybe());
		$x = $this->nothing();
	}
}

/**
 * @return void
 */
function plain(): int
{
	return 1;
}

function caller(): void
{
	\PHPStan\dumpType(plain());
	$y = plain();
}
