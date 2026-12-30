<?php declare(strict_types = 1);

namespace InheritedNativeUnion;

use function PHPStan\dumpType;

interface Jsonable
{
	/** @return string */
	public function toJson();
}

interface Named
{
	/** @return string */
	public function name();

	/** @return non-empty-string */
	public function key();

	/** @return string */
	public function id();

	/** @return ($raw is true ? int : non-empty-string) */
	public function size(bool $raw);
}

abstract class Base implements Jsonable
{
	public function toJson(): false|string
	{
		return json_encode([]);
	}
}

final class Item extends Base implements Named
{
	public function name(): ?string
	{
		return null;
	}

	public function key(): int|string
	{
		return 1;
	}

	public function id(): string
	{
		return 'x';
	}

	public function size(bool $raw): false|int|string
	{
		return false;
	}
}

function read(Item $item): string
{
	dumpType($item->toJson());
	dumpType($item->name());
	dumpType($item->key());
	dumpType($item->id());
	dumpType($item->size(true));
	dumpType($item->size(false));

	return $item->toJson();
}
