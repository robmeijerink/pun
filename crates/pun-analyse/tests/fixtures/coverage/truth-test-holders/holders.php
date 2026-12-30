<?php declare(strict_types = 1);

namespace TruthTestHolders;

use function PHPStan\dumpType;

final class Song
{
	public bool $new = false;

	public ?Song $next = null;

	public function modified(): bool
	{
		return $this->new;
	}
}

function negation(?Song $song): void
{
	echo 1;
	$isNew = !$song;
	if (!$isNew) {
		dumpType($song);
	}
	if ($isNew === false) {
		dumpType($song);
	}
}

function casts(?Song $song): void
{
	echo 1;
	$has = (bool) $song;
	if ($has) {
		dumpType($song);
	}
	$also = !!$song;
	if ($also) {
		dumpType($song);
	}
}

function constructs(?Song $song, ?Song $other): void
{
	echo 1;
	$set = isset($song);
	if ($set) {
		dumpType($song);
	}
	$empty = empty($other);
	if (!$empty) {
		dumpType($other);
	}
	if ($empty) {
		dumpType($other);
	}
}

function property(Song $song): void
{
	echo 1;
	$last = !$song->next;
	if (!$last) {
		dumpType($song->next);
	}
}

// the scan of a file: a new one has no song yet
function sync(?Song $song, bool $force): Song
{
	$isNew = !$song;
	$isModified = $song && $song->modified();
	$either = $isNew || $isModified;

	if (!$either && !$force) {
		return $song;
	}

	if ($isNew) {
		$song = new Song();
	} else {
		dumpType($song);
	}

	return $song;
}

function reassigned(?Song $song, ?Song $other): void
{
	echo 1;
	$isNew = !$song;
	$song = $other;
	if (!$isNew) {
		dumpType($song);
	}
}

// PHPStan's empty() says nothing when true, and `!` of an offset says nothing at all
/** @param array{a?: int|null} $data */
function silent(?string $name, int|string|null $id, array $data): void
{
	echo 1;
	$blank = empty($name);
	if ($blank) {
		dumpType($name);
	} else {
		dumpType($name);
	}
	$present = !empty($id);
	if ($present) {
		dumpType($id);
	} else {
		dumpType($id);
	}
	$unset = empty($data['a']);
	if ($unset) {
		dumpType($data);
	}
	$missing = !$data['a'];
	if ($missing) {
		dumpType($data);
	} else {
		dumpType($data);
	}
}
