<?php declare(strict_types = 1);

namespace ConstructorThrowTypes;

final class Known
{
    public const FIRST = 1;
    public int $id = 1;
    public static int $count = 0;

    public function run(): void
    {
    }

    public static function make(): void
    {
    }
}

class Inspector extends \ReflectionClass
{
    /** @param class-string $class */
    public function __construct(string $class)
    {
        try {
            parent::__construct($class);
        } catch (\ReflectionException $e) {
        }
    }
}

function known(): void
{
}

/** @param int<1, 5> $positive */
function divides(int $any, int $positive, string $numeric): void
{
    try {
        $a = intdiv($any, 2);
    } catch (\DivisionByZeroError $e) {
    } catch (\ArithmeticError $e) {
    }
    try {
        $a = intdiv($any, 0);
    } catch (\DivisionByZeroError $e) {
    } catch (\ArithmeticError $e) {
    }
    try {
        $a = intdiv($any, -1);
    } catch (\DivisionByZeroError $e) {
    }
    try {
        $a = intdiv(10, -1);
    } catch (\ArithmeticError $e) {
    }
    try {
        $a = intdiv(PHP_INT_MIN, -1);
    } catch (\ArithmeticError $e) {
    }
    try {
        $a = intdiv($any, $positive);
    } catch (\ArithmeticError $e) {
    }
    try {
        $a = intdiv(10, $any);
    } catch (\DivisionByZeroError $e) {
    }
    try {
        $a = intdiv(num2: 2, num1: 0);
    } catch (\DivisionByZeroError $e) {
    }
    try {
        $a = intdiv(num2: 0, num1: 2);
    } catch (\DivisionByZeroError $e) {
    }
}

/**
 * @param list<string> $list
 * @param array{string, string} $pair
 * @param array{0: string, 1?: string} $maybe
 * @param list<array<int>> $arrays
 */
function combines(array $list, array $pair, array $maybe, array $arrays): void
{
    echo 'combines';
    try {
        $a = array_combine(['a', 'b'], [1, 2]);
    } catch (\ValueError $e) {
    }
    try {
        $a = array_combine(['a', 'b'], [1]);
    } catch (\ValueError $e) {
    }
    try {
        $a = array_combine($list, [1]);
    } catch (\ValueError $e) {
    }
    try {
        $a = array_combine($list, $list);
    } catch (\ValueError $e) {
    }
    try {
        $a = array_combine($pair, [1, 2]);
    } catch (\ValueError $e) {
    }
    try {
        $a = array_combine(['a', 'b'], $maybe);
    } catch (\ValueError $e) {
    }
    try {
        $a = array_combine([1.5, true], [1, 2]);
    } catch (\ValueError $e) {
    }
    try {
        $a = array_combine($arrays, [1]);
    } catch (\ValueError $e) {
    }
    try {
        $a = array_combine([], []);
    } catch (\ValueError $e) {
    }
    try {
        $a = array_combine([null], [1]);
    } catch (\ValueError $e) {
    }
    try {
        $a = array_combine([[1]], [1]);
    } catch (\ValueError $e) {
    }
    try {
        $a = array_combine(values: [1], keys: ['a', 'b']);
    } catch (\ValueError $e) {
    }
}

/**
 * @param class-string $class
 * @param class-string|object $either
 */
function classes(string $class, string $any, object $object, $either, bool $flag): void
{
    try {
        $r = new \ReflectionClass(\stdClass::class);
    } catch (\ReflectionException $e) {
    }
    try {
        $r = new \ReflectionClass($class);
    } catch (\ReflectionException $e) {
    }
    try {
        $r = new \ReflectionClass($object);
    } catch (\ReflectionException $e) {
    }
    try {
        $r = new \ReflectionClass($either);
    } catch (\ReflectionException $e) {
    }
    try {
        $r = new \ReflectionClass($any);
    } catch (\ReflectionException $e) {
    }
    try {
        $r = new \ReflectionClass('Missing\Type');
    } catch (\ReflectionException $e) {
    }
    try {
        $r = new \ReflectionObject($object);
    } catch (\ReflectionException $e) {
    }
    try {
        $r = new \ReflectionClassConstant(Known::class, 'FIRST');
    } catch (\ReflectionException $e) {
    }
    try {
        $r = new \ReflectionClassConstant(Known::class, 'SECOND');
    } catch (\ReflectionException $e) {
    }
    try {
        $r = new \ReflectionClassConstant($object, 'FIRST');
    } catch (\ReflectionException $e) {
    }
    try {
        $r = new \ReflectionClassConstant(Known::class, $any);
    } catch (\ReflectionException $e) {
    }
}

/** @param class-string<Known> $known */
function members(string $known, string $any, bool $flag): void
{
    try {
        $r = new \ReflectionFunction('strlen');
    } catch (\ReflectionException $e) {
    }
    try {
        $r = new \ReflectionFunction('ConstructorThrowTypes\known');
    } catch (\ReflectionException $e) {
    }
    try {
        $r = new \ReflectionFunction('\strlen');
    } catch (\ReflectionException $e) {
    }
    try {
        $r = new \ReflectionFunction('no_such_function');
    } catch (\ReflectionException $e) {
    }
    try {
        $r = new \ReflectionFunction('');
    } catch (\ReflectionException $e) {
    }
    try {
        $r = new \ReflectionFunction($any);
    } catch (\ReflectionException $e) {
    }
    try {
        $r = new \ReflectionFunction(static fn (): int => 1);
    } catch (\ReflectionException $e) {
    }
    try {
        $r = new \ReflectionFunction($flag ? 'strlen' : 'known');
    } catch (\ReflectionException $e) {
    }
    try {
        $r = new \ReflectionMethod(Known::class, 'RUN');
    } catch (\ReflectionException $e) {
    }
    try {
        $r = new \ReflectionMethod(Known::class, 'missing');
    } catch (\ReflectionException $e) {
    }
    try {
        $r = new \ReflectionMethod($known, 'run');
    } catch (\ReflectionException $e) {
    }
    try {
        $r = new \ReflectionMethod($known, $flag ? 'run' : 'make');
    } catch (\ReflectionException $e) {
    }
    try {
        $r = new \ReflectionMethod(new Known(), 'run');
    } catch (\ReflectionException $e) {
    }
    try {
        $r = new \ReflectionMethod(Known::class, $any);
    } catch (\ReflectionException $e) {
    }
    try {
        $r = new \ReflectionMethod('ConstructorThrowTypes\Known::run');
    } catch (\ReflectionException $e) {
    }
    try {
        $r = new \ReflectionProperty(Known::class, 'id');
    } catch (\ReflectionException $e) {
    }
    try {
        $r = new \ReflectionProperty(Known::class, 'count');
    } catch (\ReflectionException $e) {
    }
    try {
        $r = new \ReflectionProperty($known, 'id');
    } catch (\ReflectionException $e) {
    }
    try {
        $r = new \ReflectionProperty(property: 'id', class: Known::class);
    } catch (\ReflectionException $e) {
    }
    try {
        $r = new \ReflectionProperty(\Exception::class, 'message');
    } catch (\ReflectionException $e) {
    }
    try {
        $r = new \ReflectionProperty('Missing\Type', 'id');
    } catch (\ReflectionException $e) {
    }
}

function documents(\DOMDocument $document, string $any, bool $flag): void
{
    try {
        $s = new \SimpleXMLElement('<a/>');
    } catch (\Exception $e) {
    }
    try {
        $s = new \SimpleXMLElement($flag ? '<a><b id="1">x</b></a>' : '<c></c>');
    } catch (\Exception $e) {
    }
    try {
        $s = new \SimpleXMLElement('<a>');
    } catch (\Exception $e) {
    }
    try {
        $s = new \SimpleXMLElement('');
    } catch (\Exception $e) {
    }
    try {
        $s = new \SimpleXMLElement($any);
    } catch (\Exception $e) {
    }
    try {
        $n = $document->createElement('item');
    } catch (\DOMException $e) {
    }
    try {
        $n = $document->createElement('xs:element');
    } catch (\DOMException $e) {
    }
    try {
        $n = $document->createElement($flag ? 'item' : '1item');
    } catch (\DOMException $e) {
    }
    try {
        $n = $document->createElement('');
    } catch (\DOMException $e) {
    }
    try {
        $n = $document->createElement('élan');
    } catch (\DOMException $e) {
    }
    try {
        $n = $document->createElement($any);
    } catch (\DOMException $e) {
    }
}
