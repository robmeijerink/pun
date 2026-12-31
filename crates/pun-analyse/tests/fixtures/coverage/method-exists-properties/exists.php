<?php declare(strict_types = 1);

namespace MethodExistsProperties;

class A {}
class C {}

final class Has
{
    /** @var class-string<A> */ public string $type = A::class;
    /** @var class-string<A>|A */ public string|A $either = A::class;
    /** @var array<string, class-string<A>> */ public array $map = [];
    public A $object;

    /** @param class-string<A> $local */
    public function run(string $local): void
    {
        if (method_exists($this->type, 'zap')) { \PHPStan\dumpType($this->type); $this->type::zap(); $this->type::other(); }
        if (method_exists($this->either, 'zap')) { \PHPStan\dumpType($this->either); }
        if (method_exists($this->map['k'], 'zap')) { \PHPStan\dumpType($this->map['k']); $this->map['k']::zap(); }
        if (method_exists($this->object, 'zap')) { \PHPStan\dumpType($this->object); $this->object->zap(); }
        if (method_exists($local, 'zap')) { \PHPStan\dumpType($local); $local::zap(); $local::other(); }
        if (method_exists($local, 'zap') && method_exists($local, 'zip')) { \PHPStan\dumpType($local); $local::zap(); $local::zip(); }
        if (property_exists($this->type, 'zap')) { \PHPStan\dumpType($this->type); echo $this->type::$zap; }
        if (property_exists($local, 'zap')) { \PHPStan\dumpType($local); echo $local::$zap; }
    }
}

/** @template T of A */
final class Tpl
{
    /** @var class-string<T> */ public string $type;
    /** @var object */ public object $any;
    public mixed $mixed;
    public A|C $union;
    /** @var array<string, A> */ public array $objects = [];

    /** @param class-string<T> $type */
    public function __construct(string $type) { $this->type = $type; }

    public function run(string $name): void
    {
        if (method_exists($this->type, 'zap')) { \PHPStan\dumpType($this->type); $this->type::zap(); $this->type::other(); }
        if (method_exists($this->any, 'zap')) { \PHPStan\dumpType($this->any); $this->any->zap(); $this->any->other(); }
        if (method_exists($this->mixed, 'zap')) { \PHPStan\dumpType($this->mixed); }
        if (method_exists($this->union, 'zap')) { \PHPStan\dumpType($this->union); $this->union->zap(); $this->union->other(); }
        if (method_exists($this->objects[$name], 'zap')) { \PHPStan\dumpType($this->objects[$name]); $this->objects[$name]->zap(); }
        if (method_exists($this->union, 'zap')) { $this->union = new C(); \PHPStan\dumpType($this->union); $this->union->zap(); }
        if (method_exists($this->union, 'zap') && method_exists($this->union, 'Zip')) { \PHPStan\dumpType($this->union); $this->union->ZAP(); $this->union->zip(); }
        if (method_exists($this->type, 'zap')) { $this->run('x'); $this->type::zap(); }
    }
}

final class En
{
    /** @var class-string<\UnitEnum> */ protected string $type;
    /** @param class-string<\UnitEnum> $type */
    public function __construct(string $type) { $this->type = $type; }

    public function passes(mixed $value): bool
    {
        if ($value instanceof $this->type) { return true; }
        if (is_null($value) || ! enum_exists($this->type) || ! method_exists($this->type, 'tryFrom')) { return false; }
        try {
            \PHPStan\dumpType($this->type);
            $value = $this->type::tryFrom($value);
            return ! is_null($value);
        } catch (\TypeError) {
            return false;
        }
    }

    /** @param class-string<\UnitEnum> $t */
    public function local(string $t): void
    {
        if (! method_exists($t, 'tryFrom')) { return; }
        \PHPStan\dumpType($t);
        echo $t::tryFrom(1) === null;
    }
}
