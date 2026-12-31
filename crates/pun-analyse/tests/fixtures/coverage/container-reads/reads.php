<?php declare(strict_types = 1);

namespace ContainerReads;

use function PHPStan\dumpType;

class Model
{
}

class Song extends Model
{
	public int $id = 1;
}

/**
 * @template TKey of array-key
 * @template TModel of Model
 * @implements \IteratorAggregate<TKey, TModel>
 */
class Collection implements \IteratorAggregate
{
	/** @return \Iterator<TKey, TModel> */
	public function getIterator(): \Iterator
	{
		return new \ArrayIterator([]);
	}

	/** @return TModel|null */
	public function first()
	{
		return null;
	}
}

/** @implements \ArrayAccess<string, int> */
abstract class Bag implements \ArrayAccess
{
}

// one type argument of two is what the class iterates
/**
 * @param Collection<Song> $songs
 * @param Collection<int, Song> $both
 */
function iterate(Collection $songs, Collection $both): void
{
	echo 1;
	foreach ($songs as $key => $song) {
		dumpType($key);
		dumpType($song);
		echo $song->id;
	}
	foreach ($both as $key => $song) {
		dumpType($key);
		dumpType($song);
	}
	dumpType($songs->first());
}

// a `false` or `null` beside an object does not spoil its offset
/**
 * @param Bag|false $bag
 * @param \SimpleXMLElement|false $xml
 */
function offsets($bag, $xml, ?Bag $maybe, ?\SimpleXMLElement $node): void
{
	echo 1;
	dumpType($bag['a']);
	dumpType($xml['a']);
	dumpType($maybe['a']);
	dumpType($node['a']);
}

interface App
{
}

// an object without offsets reads as `mixed`, so the read after it is not one of `null`
/**
 * @param App|false $app
 * @param App|Bag $either
 */
function noOffsets($app, $either): void
{
	echo 1;
	$config = $app['config']['disks'] ?? [];
	dumpType($config['throw'] ?? false);
	dumpType($either['a']['b'] ?? false);
}
