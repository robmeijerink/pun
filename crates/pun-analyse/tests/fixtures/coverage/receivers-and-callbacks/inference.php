<?php

namespace ReceiversAndCallbacks;

abstract class Pref
{
    public static function make(mixed $x): static { return new static(); }
    public function key(): string { return 'a'; }
    public static function self2(): self { return new Sub(); }
}
class Sub extends Pref {}

/** @param class-string<Pref> $class */
function two(string $class, Pref $p): void
{
    $proto = new $class();
    \PHPStan\dumpType($proto::make(1));
    \PHPStan\dumpType($p::make(1));
    \PHPStan\dumpType($class::make(1));
    \PHPStan\dumpType($p->make(1));
}

/** @param array<string> $xs */
function three(array $xs): void
{
    \PHPStan\dumpType(array_filter($xs, static fn (string $c): bool => is_subclass_of($c, Pref::class)));
    \PHPStan\dumpType(array_filter($xs, static fn (string $c): bool => is_subclass_of($c, Pref::class) && !(new \ReflectionClass($c))->isAbstract()));
    \PHPStan\dumpType(array_filter($xs, static fn (string $c): bool => is_a($c, Pref::class, true)));
    foreach ($xs as $c) {
        if (is_subclass_of($c, Pref::class)) { \PHPStan\dumpType($c); }
        if (is_subclass_of($c, Pref::class) && !(new \ReflectionClass($c))->isAbstract()) { \PHPStan\dumpType($c); }
    }
}

/** @return array<string> */
function guids(): array { return []; }
function four(): void
{
    $x = array_flip(array_filter(guids(), static fn (?string $g): bool => $g !== null));
    \PHPStan\dumpType($x);
}

/** @return \Generator<non-empty-string, int> */
function gen(): \Generator { yield 'a' => 1; }
function five(): void
{
    \PHPStan\dumpType(fn () => yield from gen());
    \PHPStan\dumpType(function () { yield from gen(); });
    \PHPStan\dumpType(function () { return yield from gen(); });
    \PHPStan\dumpType(fn () => yield 5);
}

class A2
{
    /** @phpstan-assert-if-true list<mixed> $a */
    public static function isList($a): bool { return array_is_list($a); }
}
function six(mixed $v): void
{
    if (is_scalar($v) || $v === null) {
    } elseif (is_array($v)) {
        \PHPStan\dumpType(A2::isList($v));
        \PHPStan\dumpType(array_is_list($v));
    }
    if (is_array($v)) {
        \PHPStan\dumpType(A2::isList($v));
        \PHPStan\dumpType(array_is_list($v));
    }
}

class Row {}
trait Writes
{
    public function go(bool $b): void
    {
        $this->last = $b ? $this->make() : $this->other();
    }
    /** @return Row|null */
    private function other() { return null; }
    private function make(): Row { return new Row(); }
}

class Item
{
    use Writes;
    private ?Row $last = null;
    public function get(): ?Row { return $this->last; }
}
/** @param array<string> $xs */
function pod2(array $xs): void
{
    $existing = array_flip(array_filter($xs, static fn (?string $g): bool => $g !== null));
    array_map(static fn (?string $g): bool => $g !== null, $xs);
    array_map(static function (?string $g): bool { return $g !== null; }, $xs);
}
