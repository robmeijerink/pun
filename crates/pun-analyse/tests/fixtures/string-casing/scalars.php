<?php
namespace ScalarConcat;
use function PHPStan\dumpType;

/**
 * @param int<0, max> $nonNegative
 * @param int<1, 20> $small
 * @param int<-5, 5> $signed
 * @param positive-int $positive
 * @param int<0, 100> $hundred
 * @param int<0, 1> $bit
 * @param numeric-string $numeric
 * @param non-empty-string $nonEmpty
 */
function concat(int $int, int $nonNegative, int $small, int $signed, int $positive, int $hundred, int $bit, float $float, string $numeric, string $nonEmpty, string $plain, bool $bool): void
{
    dumpType($int . $int);
    dumpType($int . '');
    dumpType('' . $int);
    dumpType($int . '5');
    dumpType($int . '-5');
    dumpType($numeric . '5');
    dumpType($numeric . '-5');
    dumpType($numeric . '5e3');
    dumpType($numeric . "5\n");
    dumpType($int . $nonNegative);
    dumpType($int . $signed);
    dumpType($nonNegative . $positive);
    dumpType($hundred . $bit);
    dumpType($float . '');
    dumpType((string) $float);
    dumpType($float . $int);
    dumpType($int . 'x');
    dumpType($int . 'X');
    dumpType($small . 'px');
    dumpType($bool . $int);
    dumpType($plain . $int);
    dumpType($nonEmpty . $int);
    dumpType($int . $int . $int);
    dumpType('-' . $nonNegative);
}
