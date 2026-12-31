<?php

namespace PropertyAssignedType;

final class Discovery
{
	/** @var array<string, mixed>|null */
	private ?array $doc = null;

	/** @var array<string, string> */
	private array $names = [];

	/** @var non-empty-string */
	private string $title = 'a';

	/** @var positive-int */
	public int $count = 1;

	/** @var int|null */
	private ?int $size = null;

	private static ?array $shared = null;

	/** @var array<int, int>|null */
	private static ?array $ids = null;

	public function assigns(mixed $value, ?array $given, array $plain, string $s): void
	{
		echo 1;
		$this->doc = $value;
		\PHPStan\dumpType($this->doc);
		$this->doc = $given;
		\PHPStan\dumpType($this->doc);
		$this->names = $plain;
		\PHPStan\dumpType($this->names);
		$this->names = $value;
		\PHPStan\dumpType($this->names);
		$this->title = $value;
		\PHPStan\dumpType($this->title);
		$this->title = $s;
		\PHPStan\dumpType($this->title);
		$this->count = $value;
		\PHPStan\dumpType($this->count);
		self::$ids = $given;
		\PHPStan\dumpType(self::$ids);
	}

	public function coalesces(mixed $value, int $i): void
	{
		echo 1;
		$this->doc ??= $value;
		\PHPStan\dumpType($this->doc);
		$this->size ??= $i;
		\PHPStan\dumpType($this->size);
		self::$shared ??= $value;
		\PHPStan\dumpType(self::$shared);
	}

	public function read(mixed $value): string
	{
		$this->doc ??= $value;

		return $this->doc['issuer'];
	}

	public function values(): void
	{
		echo 1;
		\PHPStan\dumpType([$this->names, $this->title, $this->size, self::$shared, self::$ids]);
	}
}
