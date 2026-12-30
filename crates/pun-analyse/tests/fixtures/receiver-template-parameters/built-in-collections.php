<?php declare(strict_types = 1);

namespace BuiltInCollections;

final class Item {}

/** @extends \ArrayObject<int, Item> */
final class Items extends \ArrayObject {}

/**
 * @param \ArrayObject<int, Item> $object
 * @param \ArrayIterator<int, Item> $iterator
 * @param \SplObjectStorage<Item, int> $storage
 * @param \SplDoublyLinkedList<Item> $list
 * @param \SplQueue<Item> $queue
 * @param \Fiber<int, int, int, int> $fiber
 * @param \Fiber<void, void, void, void> $voidFiber
 */
function typed(
    \ArrayObject $object,
    \ArrayIterator $iterator,
    \SplObjectStorage $storage,
    \SplDoublyLinkedList $list,
    \SplQueue $queue,
    \Fiber $fiber,
    \Fiber $voidFiber,
    Items $items,
): void {
    $object->append(new \Exception());
    $object->offsetSet(1, new \Exception());
    $iterator->offsetSet(1, new \Exception());
    $storage->offsetSet(new Item(), 'x');
    $list->push(new \Exception());
    $queue->enqueue('x');
    $fiber->resume('x');
    $voidFiber->resume(1);
    $items->append(new \Exception());

    $object->append(new Item());
    $object->offsetSet(1, new Item());
    $iterator->offsetSet(1, new Item());
    $storage->offsetSet(new Item(), 3);
    $list->push(new Item());
    $queue->enqueue(new Item());
    $fiber->resume(2);
    $items->append(new Item());
}

function unbound(\ArrayObject $object, \SplObjectStorage $storage, \Fiber $fiber): void
{
    $object->append(new \Exception());
    $object->offsetSet(1, 'x');
    $storage->offsetSet('x', 1);
    $storage->offsetSet(new Item(), 'x');
    $fiber->resume('x');
}
