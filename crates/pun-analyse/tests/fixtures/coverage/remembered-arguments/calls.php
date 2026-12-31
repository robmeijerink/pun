<?php

namespace RememberedArguments;

final class Item
{
	public int $count = 0;

	public function reset(): void
	{
		$this->count = 0;
	}

	public function fresh(): self
	{
		return $this;
	}

	/** @return $this */
	public function refresh()
	{
		return $this;
	}

	public function same(): bool
	{
		return true;
	}

	public function wipe(): void
	{
		$this->count = 0;
	}
}

final class Folders
{
	public function of(mixed $v): ?Item
	{
		return rand() > 0 ? new Item() : null;
	}
}

function find(mixed $v): ?Item
{
	return rand() > 0 ? new Item() : null;
}

/** @param array{token: string, other: string} $data */
function offsets(array $data, string $k): void
{
	echo 1;
	assert(find($data['token']) !== null);
	\PHPStan\dumpType(find($data['token']));
	\PHPStan\dumpType(find($data['other']));
	$data['other'] = 'x';
	\PHPStan\dumpType(find($data['token']));
	assert(find($data[$k]) !== null);
	\PHPStan\dumpType(find($data[$k]));
	$k = 'token';
	\PHPStan\dumpType(find($data[$k]));
	assert(find($data['token']) !== null);
	unset($data['token']);
	\PHPStan\dumpType(find($data['token'] ?? null));
}

function calls(Item $item, Folders $folders, string $s): void
{
	echo 1;
	assert($folders->of($item->fresh()) !== null);
	\PHPStan\dumpType($folders->of($item->fresh()));
	assert(find(strtolower($s)) !== null);
	\PHPStan\dumpType(find(strtolower($s)));
	$s = 'b';
	\PHPStan\dumpType(find(strtolower($s)));
	assert(find(rand()) !== null);
	\PHPStan\dumpType(find(rand()));
	assert(find(strlen(uniqid())) !== null);
	\PHPStan\dumpType(find(strlen(uniqid())));
	assert($folders->of($item->fresh()) !== null);
	$item->reset();
	\PHPStan\dumpType($folders->of($item->fresh()));
}

function receivers(Item $item): void
{
	echo 1;
	assert(find($item) !== null);
	$item->fresh();
	\PHPStan\dumpType(find($item));
	$item->wipe();
	\PHPStan\dumpType(find($item));
}

final class Album
{
	public ?string $cover = null;
}

/** @phpstan-assert true $v */
function assertTrue(mixed $v): void {}

final class Library
{
	public Folders $folders;

	/** A property argument is written to: the call is not remembered through it. */
	public function cover(Album $album): void
	{
		if (find($album->cover) !== null) {
			return;
		}

		$album->cover = 'y';
		\PHPStan\dumpType(find($album->cover));
	}

	/** A method call argument, on a property, checked through a nullsafe call. */
	public function folder(Item $item): void
	{
		echo 1;
		assertTrue($this->folders->of($item->fresh())?->same());
		\PHPStan\dumpType($this->folders->of($item->fresh()));
	}

	/** A call returning `$this` among the arguments keeps the call remembered. */
	public function fluent(Item $item): void
	{
		echo 1;
		assert(find($item->refresh()) !== null);
		\PHPStan\dumpType(find($item->refresh()));
	}
}

