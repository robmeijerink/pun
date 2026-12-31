<?php declare(strict_types = 1);

namespace ClassStringOverlap;

interface I {}
interface J {}
class A {}
class B extends A {}
class C {}
final class F {}
class M {}

/**
 * @template T of M
 * @template U of M
 * @template V of I
 * @template W of A
 */
final class G
{
    /**
     * @param class-string<T> $t
     * @param class-string<U> $u
     * @param class-string<V> $v
     * @param class-string<W> $w
     * @param class-string<I> $i
     * @param class-string<J> $j
     * @param class-string<A> $a
     * @param class-string<B> $b
     * @param class-string<C> $c
     * @param class-string<F> $f
     * @param class-string $any
     */
    public function run(string $t, string $u, string $v, string $w, string $i, string $j, string $a, string $b, string $c, string $f, string $any): void
    {
        if ($t === $u) { echo 1; }
        if ($t === $v) { echo 2; }
        if ($t === $w) { echo 3; }
        if ($i === $j) { echo 4; }
        if ($a === $b) { echo 5; }
        if ($a === $c) { echo 6; }
        if ($i === $f) { echo 7; }
        if ($w === $b) { echo 8; }
        if ($w === $c) { echo 9; }
        if ($v === $f) { echo 10; }
        if ($v === $j) { echo 11; }
        if ($any === $t) { echo 12; }
        if ($t === C::class) { echo 13; }
        if ($w === B::class) { echo 14; }
        if ($i === $a) { echo 15; }
        if ($f === F::class) { echo 16; }
    }
}

/**
 * @template TR of M
 * @template TD of M
 */
abstract class Rel
{
    /** @var TR */ protected M $related;
    /** @var TD */ protected M $parent;
    /** @return TR */ public function getRelated(): M { return $this->related; }
    /** @return TD */ public function getParent(): M { return $this->parent; }
    public function same(): void
    {
        if (get_class($this->getParent()) === get_class($this->getRelated())) { echo 1; }
        if ($this->getParent()::class === $this->getRelated()::class) { echo 1; }
        if ($this->getParent() === $this->getRelated()) { echo 1; }
    }
}
