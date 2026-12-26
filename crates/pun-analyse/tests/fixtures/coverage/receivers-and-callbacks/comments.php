<?php
namespace CommentedDocs;
class Model {}
class Album extends Model {}
/**
 * @template K
 * @template-covariant V
 */
class Coll {}

/** @template T of Model */
interface Scoutable
{
    /** @return Coll<array-key, T> */
    public function search(string $k): Coll;
}
/** @template T of Model */
interface Contract
{
    /** @return Coll<array-key, T> */
    public function getAll(): Coll;
    /** @return Coll<array-key, T> */
    public function other(): Coll;
}
/**
 * @template T of Model
 * @implements Contract<T>
 */
abstract class Repo implements Contract
{
    /** @inheritDoc */
    public function getAll(): Coll { return new Coll(); }
    public function other(): Coll { return new Coll(); }
}
/**
 * @extends Repo<Album>
 * @implements Scoutable<Album>
 */
// @mago-ignore lint:too-many-methods
class AlbumRepo extends Repo implements Scoutable
{
    /** @return Coll<int, Album> */
    # one

    // two
    private function mk(): Coll { return new Coll(); }
    public function search(string $k): Coll { return $this->mk(); }
    public function getAll(): Coll { return $this->mk(); }
    /** @inheritDoc */
    public function other(): Coll { return $this->mk(); }
}
/** @extends Repo<Album> */
class Album2Repo extends Repo
{
    public function getAll(): Coll { \PHPStan\dumpType($this->other()); return new Coll(); }
}
function t(AlbumRepo $r): void
{
    \PHPStan\dumpType($r->search('a'));
    \PHPStan\dumpType($r->getAll());
    \PHPStan\dumpType($r->other());
}
