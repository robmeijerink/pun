<?php

declare(strict_types=1);

namespace MoreThrowTypes;

class Foo
{
    public const BAR = 1;
    public int $prop = 0;
    public static int $static = 0;

    public function run(): void {}
}

/**
 * @param class-string<Foo> $fooClass
 */
function f(int $a, int $b, string $s, string $fooClass, object $o, \DOMDocument $doc): int
{
    try { $x = intdiv($a, 2); } catch (\DivisionByZeroError $e) {} catch (\ArithmeticError $e) {}
    try { $x = intdiv($a, $b); } catch (\DivisionByZeroError $e) {} catch (\ArithmeticError $e) {}
    try { $x = intdiv(10, -1); } catch (\ArithmeticError $e) {}
    try { $y = array_combine(['a', 'b'], [1, 2]); } catch (\ValueError $e) {}
    try { $y = array_combine(['a', 'b'], [1]); } catch (\ValueError $e) {}
    try { $y = array_combine([$s], [1]); } catch (\ValueError $e) {}
    try { $r = new \ReflectionClass(Foo::class); } catch (\ReflectionException $e) {}
    try { $r = new \ReflectionClass($o); } catch (\ReflectionException $e) {}
    try { $r = new \ReflectionClass($s); } catch (\ReflectionException $e) {}
    try { $r = new \ReflectionClassConstant(Foo::class, 'BAR'); } catch (\ReflectionException $e) {}
    try { $r = new \ReflectionClassConstant(Foo::class, 'NOPE'); } catch (\ReflectionException $e) {}
    try { $r = new \ReflectionFunction('strlen'); } catch (\ReflectionException $e) {}
    try { $r = new \ReflectionFunction('nope_nope'); } catch (\ReflectionException $e) {}
    try { $r = new \ReflectionMethod(Foo::class, 'run'); } catch (\ReflectionException $e) {}
    try { $r = new \ReflectionMethod($fooClass, 'run'); } catch (\ReflectionException $e) {}
    try { $r = new \ReflectionMethod(Foo::class, 'nope'); } catch (\ReflectionException $e) {}
    try { $r = new \ReflectionProperty(Foo::class, 'prop'); } catch (\ReflectionException $e) {}
    try { $r = new \ReflectionProperty(Foo::class, 'static'); } catch (\ReflectionException $e) {}
    try { $d = $doc->createElement('div'); } catch (\DOMException $e) {}
    try { $d = $doc->createElement('1div'); } catch (\DOMException $e) {}
    try { $d = $doc->createElement($s); } catch (\DOMException $e) {}
    try { $x = new \SimpleXMLElement('<root><a>1</a></root>'); } catch (\Exception $e) {}
    try { $x = new \SimpleXMLElement('<root><a></root>'); } catch (\Exception $e) {}
    try { $x = new \SimpleXMLElement($s); } catch (\Exception $e) {}

    return 1;
}
