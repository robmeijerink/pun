<?php declare(strict_types = 1);

namespace PropertyConditionNarrowing;

use function PHPStan\dumpType;

enum Role: string
{
	case Admin = 'admin';
}

final class Item
{
	public ?string $name = null;

	public ?Item $child = null;

	/** @var array<string, int> */
	public array $map = [];

	public static function make(): Item
	{
		return new Item();
	}

	public function label(): ?string
	{
		return $this->name;
	}
}

final class Holder
{
	public function __construct(private ?Item $item = null)
	{
	}

	public function arrow(): void
	{
		if (!$this->item) {
			throw new \LogicException();
		}

		dumpType($this->item);
		echo count([fn () => dumpType($this->item)]);
	}
}

/** @param class-string<Item>|null $class */
function calls(mixed $value, ?string $class): void
{
	echo Role::from($value)->value;
	echo Role::tryFrom($value)?->value;
	dumpType($class::make());
}

// a condition on a property leaves its object nullable
function truthy(?Item $item): void
{
	echo 1;
	if ($item->name) {
		dumpType($item);
	}
}

function notNull(?Item $item): void
{
	echo 1;
	if ($item->name !== null) {
		dumpType($item);
	}
}

function classCheck(?Item $item): void
{
	echo 1;
	if ($item->child instanceof Item) {
		dumpType($item);
	}
}

function typeCheck(?Item $item): void
{
	echo 1;
	if (is_string($item->name)) {
		dumpType($item);
	}
}

function identical(?Item $item): void
{
	echo 1;
	if ($item->name === 'x') {
		dumpType($item);
	}
}

function methodResult(?Item $item): void
{
	echo 1;
	if ($item->label() !== null) {
		dumpType($item);
	}
}

function ternary(?Item $item): void
{
	echo 1;
	dumpType($item->child ? $item : null);
}

function earlyReturn(?Item $item): void
{
	echo 1;
	if ($item->child === null) {
		return;
	}
	dumpType($item);
}

// isset(), !empty(), array_key_exists() and `?->` do narrow it
function issetCheck(?Item $item): void
{
	echo 1;
	if (isset($item->name)) {
		dumpType($item);
	}
}

function notEmpty(?Item $item): void
{
	echo 1;
	if (!empty($item->name)) {
		dumpType($item);
	}
}

function issetOffset(?Item $item): void
{
	echo 1;
	if (isset($item->map['x'])) {
		dumpType($item);
	}
}

function nullsafeNotNull(?Item $item): void
{
	echo 1;
	if ($item?->child !== null) {
		dumpType($item);
	}
}

function nullsafeTruthy(?Item $item): void
{
	echo 1;
	if ($item?->child) {
		dumpType($item);
	}
}

function nullsafeInside(?Item $item): void
{
	echo 1;
	if ($item->child?->child !== null) {
		dumpType($item->child);
	}
}

function chain(?Item $item): void
{
	echo 1;
	if ($item->child !== null && $item->child->child !== null) {
		dumpType($item);
		dumpType($item->child);
	}
}

// a parameter of an arrow function shadows the outer variable and what is known of its properties
function shadowed(Item $item): void
{
	$item->name = 'x';
	echo count([fn (Item $item) => dumpType($item->name)]);
	echo count([fn () => dumpType($item->name)]);
}


// a `??` condition narrows the property, not its object
function coalesceInstanceof(?Item $item): void
{
	echo 1;
	if (($item->child ?? null) instanceof Item) {
		dumpType($item);
		dumpType($item->child);
	}
}

function coalesceNotNull(?Item $item): void
{
	echo 1;
	if (($item->name ?? null) !== null) {
		dumpType($item);
		dumpType($item->name);
	}
}

function coalesceLooseNotNull(?Item $item): void
{
	echo 1;
	if (null != ($item->name ?? null)) {
		dumpType($item);
	}
}

function coalesceNull(?Item $item): void
{
	echo 1;
	if (($item->name ?? null) === null) {
		return;
	}
	dumpType($item);
	dumpType($item->name);
}

function coalesceTruthy(?Item $item): void
{
	echo 1;
	if ($item->name ?? null) {
		dumpType($item);
		dumpType($item->name);
	}
}

function coalesceTypeCheck(?Item $item): void
{
	echo 1;
	if (is_object($item->child ?? null)) {
		dumpType($item);
		dumpType($item->child);
	}
}

function coalesceIsNull(?Item $item): void
{
	echo 1;
	if (is_null($item->child ?? null)) {
		dumpType($item);
	}
}

function coalesceNullsafe(?Item $item): void
{
	echo 1;
	if (($item?->child ?? null) instanceof Item) {
		dumpType($item);
	}
	if (($item?->name ?? null) !== null) {
		dumpType($item);
	}
	if ($item?->name ?? null) {
		dumpType($item);
	}
}

/** @param array{item?: Item} $data */
function coalesceOffset(array $data): void
{
	echo 1;
	if (($data['item'] ?? null) instanceof Item) {
		dumpType($data);
	}
}

// nor does a `??` read before the condition let it prove the object
function readBeforeCheck(?Item $item): void
{
	echo 1;
	echo $item->name ?? 'none';
	if ($item->name !== null) {
		dumpType($item);
		dumpType($item->name);
	}
}
