<?php

namespace AncestorTagPlainObject;

/** @extends FooObjectStorage<object> */
class FooObjectStorage extends \SplObjectStorage
{
}

/**
 * @template T
 * @implements \IteratorAggregate<int, T>
 */
interface Bag extends \IteratorAggregate
{
}

/** @implements Bar<int> */
class Bar implements \Countable
{
	public function count(): int { return 0; }
}
