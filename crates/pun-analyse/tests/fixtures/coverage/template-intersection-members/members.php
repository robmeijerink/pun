<?php declare(strict_types = 1);

namespace TemplateIntersectionMembers;

interface Legacy {}
interface Mock extends Legacy {}
interface Other {}
final class Unrelated {}
class Impl implements Mock {}

/**
 * @template T of object
 * @return Legacy&Mock&T
 */
function unref() { throw new \Exception(); }
\PHPStan\dumpType(unref());

/** @return Legacy&Mock&object */
function plain() { throw new \Exception(); }
\PHPStan\dumpType(plain());

/**
 * @template T
 * @param T $value
 * @return Legacy&Mock&T
 */
function resolved($value) { throw new \Exception(); }

/** @param Other|Impl $union */
function controls($union, mixed $m, Unrelated $u, int $i, object $o): void
{
    \PHPStan\dumpType(resolved($union));
    \PHPStan\dumpType(resolved($m));
    \PHPStan\dumpType(resolved($u));
    \PHPStan\dumpType(resolved($i));
    \PHPStan\dumpType(resolved($o));
    \PHPStan\dumpType(resolved(new Impl()));
}

/**
 * @template T of object
 */
class Box
{
    /** @return Legacy&Mock&T */
    public function get() { throw new \Exception(); }

    public function inside(): void
    {
        \PHPStan\dumpType($this->get());
    }
}
