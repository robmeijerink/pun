<?php

// `resolveConcatType()` of `.`, `.=` and interpolation, and `toString()`: the accessories each pair of sides keeps.

namespace ConcatAccessories;

use function PHPStan\dumpType;

/**
 * @param int $int
 * @param int<0, max> $nonNegative
 * @param int<0, 2> $small
 * @param float $float
 * @param 0.0 $zero
 * @param numeric-string $numeric
 * @param string $string
 * @param 'x' $x
 * @param '05' $digits
 * @param '-5' $minus
 * @param '1e5' $exponent
 * @param "5\n" $newline
 * @param '' $empty
 * @param '1'|'' $digitOrEmpty
 */
function intLeft($int, $nonNegative, $small, $float, $zero, $numeric, $string, $x, $digits, $minus, $exponent, $newline, $empty, $digitOrEmpty): void
{
    dumpType($int . $int);
    dumpType($int . $nonNegative);
    dumpType($int . $small);
    dumpType($int . $float);
    dumpType($int . $zero);
    dumpType($int . $numeric);
    dumpType($int . $string);
    dumpType($int . $x);
    dumpType($int . $digits);
    dumpType($int . $minus);
    dumpType($int . $exponent);
    dumpType($int . $newline);
    dumpType($int . $empty);
    dumpType($int . $digitOrEmpty);
}

/**
 * @param int<min, -1> $negative
 * @param int $int
 * @param int<0, max> $nonNegative
 * @param int<0, 2> $small
 * @param float $float
 * @param 0.0 $zero
 * @param numeric-string $numeric
 * @param string $string
 * @param 'x' $x
 * @param '05' $digits
 * @param '-5' $minus
 * @param '1e5' $exponent
 * @param "5\n" $newline
 * @param '' $empty
 * @param '1'|'' $digitOrEmpty
 */
function negativeLeft($negative, $int, $nonNegative, $small, $float, $zero, $numeric, $string, $x, $digits, $minus, $exponent, $newline, $empty, $digitOrEmpty): void
{
    dumpType($negative . $int);
    dumpType($negative . $nonNegative);
    dumpType($negative . $small);
    dumpType($negative . $float);
    dumpType($negative . $zero);
    dumpType($negative . $numeric);
    dumpType($negative . $string);
    dumpType($negative . $x);
    dumpType($negative . $digits);
    dumpType($negative . $minus);
    dumpType($negative . $exponent);
    dumpType($negative . $newline);
    dumpType($negative . $empty);
    dumpType($negative . $digitOrEmpty);
}

/**
 * @param int<0, max> $nonNegative
 * @param int $int
 * @param int<0, 2> $small
 * @param float $float
 * @param 0.0 $zero
 * @param numeric-string $numeric
 * @param string $string
 * @param 'x' $x
 * @param '05' $digits
 * @param '-5' $minus
 * @param '1e5' $exponent
 * @param "5\n" $newline
 * @param '' $empty
 * @param '1'|'' $digitOrEmpty
 */
function nonNegativeLeft($nonNegative, $int, $small, $float, $zero, $numeric, $string, $x, $digits, $minus, $exponent, $newline, $empty, $digitOrEmpty): void
{
    dumpType($nonNegative . $int);
    dumpType($nonNegative . $nonNegative);
    dumpType($nonNegative . $small);
    dumpType($nonNegative . $float);
    dumpType($nonNegative . $zero);
    dumpType($nonNegative . $numeric);
    dumpType($nonNegative . $string);
    dumpType($nonNegative . $x);
    dumpType($nonNegative . $digits);
    dumpType($nonNegative . $minus);
    dumpType($nonNegative . $exponent);
    dumpType($nonNegative . $newline);
    dumpType($nonNegative . $empty);
    dumpType($nonNegative . $digitOrEmpty);
}

/**
 * @param int<0, 2> $small
 * @param int $int
 * @param int<0, max> $nonNegative
 * @param float $float
 * @param 0.0 $zero
 * @param numeric-string $numeric
 * @param string $string
 * @param 'x' $x
 * @param '05' $digits
 * @param '-5' $minus
 * @param '1e5' $exponent
 * @param "5\n" $newline
 * @param '' $empty
 * @param '1'|'' $digitOrEmpty
 */
function smallLeft($small, $int, $nonNegative, $float, $zero, $numeric, $string, $x, $digits, $minus, $exponent, $newline, $empty, $digitOrEmpty): void
{
    dumpType($small . $int);
    dumpType($small . $nonNegative);
    dumpType($small . $small);
    dumpType($small . $float);
    dumpType($small . $zero);
    dumpType($small . $numeric);
    dumpType($small . $string);
    dumpType($small . $x);
    dumpType($small . $digits);
    dumpType($small . $minus);
    dumpType($small . $exponent);
    dumpType($small . $newline);
    dumpType($small . $empty);
    dumpType($small . $digitOrEmpty);
}

/**
 * @param float $float
 * @param int $int
 * @param int<0, max> $nonNegative
 * @param int<0, 2> $small
 * @param 0.0 $zero
 * @param numeric-string $numeric
 * @param string $string
 * @param 'x' $x
 * @param '05' $digits
 * @param '-5' $minus
 * @param '1e5' $exponent
 * @param "5\n" $newline
 * @param '' $empty
 * @param '1'|'' $digitOrEmpty
 */
function floatLeft($float, $int, $nonNegative, $small, $zero, $numeric, $string, $x, $digits, $minus, $exponent, $newline, $empty, $digitOrEmpty): void
{
    dumpType($float . $int);
    dumpType($float . $nonNegative);
    dumpType($float . $small);
    dumpType($float . $float);
    dumpType($float . $zero);
    dumpType($float . $numeric);
    dumpType($float . $string);
    dumpType($float . $x);
    dumpType($float . $digits);
    dumpType($float . $minus);
    dumpType($float . $exponent);
    dumpType($float . $newline);
    dumpType($float . $empty);
    dumpType($float . $digitOrEmpty);
}

/**
 * @param 0.0 $zero
 * @param int $int
 * @param int<0, max> $nonNegative
 * @param int<0, 2> $small
 * @param float $float
 * @param numeric-string $numeric
 * @param string $string
 * @param 'x' $x
 * @param '05' $digits
 * @param '-5' $minus
 * @param '1e5' $exponent
 * @param "5\n" $newline
 * @param '' $empty
 * @param '1'|'' $digitOrEmpty
 */
function zeroLeft($zero, $int, $nonNegative, $small, $float, $numeric, $string, $x, $digits, $minus, $exponent, $newline, $empty, $digitOrEmpty): void
{
    dumpType($zero . $int);
    dumpType($zero . $nonNegative);
    dumpType($zero . $small);
    dumpType($zero . $float);
    dumpType($zero . $zero);
    dumpType($zero . $numeric);
    dumpType($zero . $string);
    dumpType($zero . $x);
    dumpType($zero . $digits);
    dumpType($zero . $minus);
    dumpType($zero . $exponent);
    dumpType($zero . $newline);
    dumpType($zero . $empty);
    dumpType($zero . $digitOrEmpty);
}

/**
 * @param numeric-string $numeric
 * @param int $int
 * @param int<0, max> $nonNegative
 * @param int<0, 2> $small
 * @param float $float
 * @param 0.0 $zero
 * @param string $string
 * @param 'x' $x
 * @param '05' $digits
 * @param '-5' $minus
 * @param '1e5' $exponent
 * @param "5\n" $newline
 * @param '' $empty
 * @param '1'|'' $digitOrEmpty
 */
function numericLeft($numeric, $int, $nonNegative, $small, $float, $zero, $string, $x, $digits, $minus, $exponent, $newline, $empty, $digitOrEmpty): void
{
    dumpType($numeric . $int);
    dumpType($numeric . $nonNegative);
    dumpType($numeric . $small);
    dumpType($numeric . $float);
    dumpType($numeric . $zero);
    dumpType($numeric . $numeric);
    dumpType($numeric . $string);
    dumpType($numeric . $x);
    dumpType($numeric . $digits);
    dumpType($numeric . $minus);
    dumpType($numeric . $exponent);
    dumpType($numeric . $newline);
    dumpType($numeric . $empty);
    dumpType($numeric . $digitOrEmpty);
}

/**
 * @param uppercase-string $upper
 * @param int $int
 * @param int<0, max> $nonNegative
 * @param int<0, 2> $small
 * @param float $float
 * @param 0.0 $zero
 * @param numeric-string $numeric
 * @param string $string
 * @param 'x' $x
 * @param '05' $digits
 * @param '-5' $minus
 * @param '1e5' $exponent
 * @param "5\n" $newline
 * @param '' $empty
 * @param '1'|'' $digitOrEmpty
 */
function upperLeft($upper, $int, $nonNegative, $small, $float, $zero, $numeric, $string, $x, $digits, $minus, $exponent, $newline, $empty, $digitOrEmpty): void
{
    dumpType($upper . $int);
    dumpType($upper . $nonNegative);
    dumpType($upper . $small);
    dumpType($upper . $float);
    dumpType($upper . $zero);
    dumpType($upper . $numeric);
    dumpType($upper . $string);
    dumpType($upper . $x);
    dumpType($upper . $digits);
    dumpType($upper . $minus);
    dumpType($upper . $exponent);
    dumpType($upper . $newline);
    dumpType($upper . $empty);
    dumpType($upper . $digitOrEmpty);
}

/**
 * @param string $string
 * @param int $int
 * @param int<0, max> $nonNegative
 * @param int<0, 2> $small
 * @param float $float
 * @param 0.0 $zero
 * @param numeric-string $numeric
 * @param 'x' $x
 * @param '05' $digits
 * @param '-5' $minus
 * @param '1e5' $exponent
 * @param "5\n" $newline
 * @param '' $empty
 * @param '1'|'' $digitOrEmpty
 */
function stringLeft($string, $int, $nonNegative, $small, $float, $zero, $numeric, $x, $digits, $minus, $exponent, $newline, $empty, $digitOrEmpty): void
{
    dumpType($string . $int);
    dumpType($string . $nonNegative);
    dumpType($string . $small);
    dumpType($string . $float);
    dumpType($string . $zero);
    dumpType($string . $numeric);
    dumpType($string . $string);
    dumpType($string . $x);
    dumpType($string . $digits);
    dumpType($string . $minus);
    dumpType($string . $exponent);
    dumpType($string . $newline);
    dumpType($string . $empty);
    dumpType($string . $digitOrEmpty);
}

/**
 * @param '-5' $minus
 * @param int $int
 * @param int<0, max> $nonNegative
 * @param int<0, 2> $small
 * @param float $float
 * @param 0.0 $zero
 * @param numeric-string $numeric
 * @param string $string
 * @param 'x' $x
 * @param '05' $digits
 * @param '1e5' $exponent
 * @param "5\n" $newline
 * @param '' $empty
 * @param '1'|'' $digitOrEmpty
 */
function minusLeft($minus, $int, $nonNegative, $small, $float, $zero, $numeric, $string, $x, $digits, $exponent, $newline, $empty, $digitOrEmpty): void
{
    dumpType($minus . $int);
    dumpType($minus . $nonNegative);
    dumpType($minus . $small);
    dumpType($minus . $float);
    dumpType($minus . $zero);
    dumpType($minus . $numeric);
    dumpType($minus . $string);
    dumpType($minus . $x);
    dumpType($minus . $digits);
    dumpType($minus . $minus);
    dumpType($minus . $exponent);
    dumpType($minus . $newline);
    dumpType($minus . $empty);
    dumpType($minus . $digitOrEmpty);
}

/**
 * @param int|null $nullableInt
 * @param int $int
 * @param int<0, max> $nonNegative
 * @param int<0, 2> $small
 * @param float $float
 * @param 0.0 $zero
 * @param numeric-string $numeric
 * @param string $string
 * @param 'x' $x
 * @param '05' $digits
 * @param '-5' $minus
 * @param '1e5' $exponent
 * @param "5\n" $newline
 * @param '' $empty
 * @param '1'|'' $digitOrEmpty
 */
function nullableIntLeft($nullableInt, $int, $nonNegative, $small, $float, $zero, $numeric, $string, $x, $digits, $minus, $exponent, $newline, $empty, $digitOrEmpty): void
{
    dumpType($nullableInt . $int);
    dumpType($nullableInt . $nonNegative);
    dumpType($nullableInt . $small);
    dumpType($nullableInt . $float);
    dumpType($nullableInt . $zero);
    dumpType($nullableInt . $numeric);
    dumpType($nullableInt . $string);
    dumpType($nullableInt . $x);
    dumpType($nullableInt . $digits);
    dumpType($nullableInt . $minus);
    dumpType($nullableInt . $exponent);
    dumpType($nullableInt . $newline);
    dumpType($nullableInt . $empty);
    dumpType($nullableInt . $digitOrEmpty);
}

/**
 * @param int|float $intOrFloat
 * @param int $int
 * @param int<0, max> $nonNegative
 * @param int<0, 2> $small
 * @param float $float
 * @param 0.0 $zero
 * @param numeric-string $numeric
 * @param string $string
 * @param 'x' $x
 * @param '05' $digits
 * @param '-5' $minus
 * @param '1e5' $exponent
 * @param "5\n" $newline
 * @param '' $empty
 * @param '1'|'' $digitOrEmpty
 */
function intOrFloatLeft($intOrFloat, $int, $nonNegative, $small, $float, $zero, $numeric, $string, $x, $digits, $minus, $exponent, $newline, $empty, $digitOrEmpty): void
{
    dumpType($intOrFloat . $int);
    dumpType($intOrFloat . $nonNegative);
    dumpType($intOrFloat . $small);
    dumpType($intOrFloat . $float);
    dumpType($intOrFloat . $zero);
    dumpType($intOrFloat . $numeric);
    dumpType($intOrFloat . $string);
    dumpType($intOrFloat . $x);
    dumpType($intOrFloat . $digits);
    dumpType($intOrFloat . $minus);
    dumpType($intOrFloat . $exponent);
    dumpType($intOrFloat . $newline);
    dumpType($intOrFloat . $empty);
    dumpType($intOrFloat . $digitOrEmpty);
}

/**
 * @param int $int
 * @param int<0, max> $nonNegative
 * @param float $float
 * @param numeric-string $numeric
 * @param string $string
 * @param 'x' $x
 * @param '05' $digits
 * @param '-5' $minus
 * @param '' $empty
 */
function intInterpolated($int, $nonNegative, $float, $numeric, $string, $x, $digits, $minus, $empty): void
{
    dumpType("{$int}{$int}");
    dumpType("{$int}{$nonNegative}");
    dumpType("{$int}{$float}");
    dumpType("{$int}{$numeric}");
    dumpType("{$int}{$string}");
    dumpType("{$int}{$x}");
    dumpType("{$int}{$digits}");
    dumpType("{$int}{$minus}");
    dumpType("{$int}{$empty}");
    dumpType("{$int}X");
    dumpType("5$int");
}

/**
 * @param int $int
 * @param int<0, max> $nonNegative
 * @param float $float
 * @param numeric-string $numeric
 * @param string $string
 * @param 'x' $x
 * @param '05' $digits
 * @param '-5' $minus
 * @param '' $empty
 */
function floatInterpolated($int, $nonNegative, $float, $numeric, $string, $x, $digits, $minus, $empty): void
{
    dumpType("{$float}{$int}");
    dumpType("{$float}{$nonNegative}");
    dumpType("{$float}{$float}");
    dumpType("{$float}{$numeric}");
    dumpType("{$float}{$string}");
    dumpType("{$float}{$x}");
    dumpType("{$float}{$digits}");
    dumpType("{$float}{$minus}");
    dumpType("{$float}{$empty}");
    dumpType("{$float}X");
    dumpType("5$float");
}

/**
 * @param int $int
 * @param int<0, max> $nonNegative
 * @param float $float
 * @param numeric-string $numeric
 * @param string $string
 * @param 'x' $x
 * @param '05' $digits
 * @param '-5' $minus
 * @param '' $empty
 */
function numericInterpolated($int, $nonNegative, $float, $numeric, $string, $x, $digits, $minus, $empty): void
{
    dumpType("{$numeric}{$int}");
    dumpType("{$numeric}{$nonNegative}");
    dumpType("{$numeric}{$float}");
    dumpType("{$numeric}{$numeric}");
    dumpType("{$numeric}{$string}");
    dumpType("{$numeric}{$x}");
    dumpType("{$numeric}{$digits}");
    dumpType("{$numeric}{$minus}");
    dumpType("{$numeric}{$empty}");
    dumpType("{$numeric}X");
    dumpType("5$numeric");
}

/**
 * @param int $int
 * @param int<min, -1> $negative
 * @param int<0, 2> $small
 * @param float $float
 * @param 0.0 $zero
 * @param -1.5 $half
 * @param 1.0 $one
 * @param numeric-string $numeric
 * @param int|float $intOrFloat
 * @param int|'x' $intOrX
 * @param int|string $intOrString
 * @param int|null $nullableInt
 * @param float|null $nullableFloat
 * @param bool $bool
 * @param null $null
 * @param 'a'|5|1.5 $enumerated
 * @param numeric $number
 * @param scalar $scalar
 * @param mixed $mixed
 * @param literal-string $literal
 * @param string $string
 * @param '' $empty
 * @param callable-string $callable
 * @param class-string $class
 */
function casts($int, $negative, $small, $float, $zero, $half, $one, $numeric, $intOrFloat, $intOrX, $intOrString, $nullableInt, $nullableFloat, $bool, $null, $enumerated, $number, $scalar, $mixed, $literal, $string, $empty, $callable, $class): void
{
    dumpType((string) $int);
    dumpType(strval($int));
    dumpType("$int");
    dumpType((string) $negative);
    dumpType(strval($negative));
    dumpType("$negative");
    dumpType((string) $small);
    dumpType(strval($small));
    dumpType("$small");
    dumpType((string) $float);
    dumpType(strval($float));
    dumpType("$float");
    dumpType((string) $zero);
    dumpType(strval($zero));
    dumpType("$zero");
    dumpType((string) $half);
    dumpType(strval($half));
    dumpType("$half");
    dumpType((string) $one);
    dumpType(strval($one));
    dumpType("$one");
    dumpType((string) $numeric);
    dumpType(strval($numeric));
    dumpType("$numeric");
    dumpType((string) $intOrFloat);
    dumpType(strval($intOrFloat));
    dumpType("$intOrFloat");
    dumpType((string) $intOrX);
    dumpType(strval($intOrX));
    dumpType("$intOrX");
    dumpType((string) $intOrString);
    dumpType(strval($intOrString));
    dumpType("$intOrString");
    dumpType((string) $nullableInt);
    dumpType(strval($nullableInt));
    dumpType("$nullableInt");
    dumpType((string) $nullableFloat);
    dumpType(strval($nullableFloat));
    dumpType("$nullableFloat");
    dumpType((string) $bool);
    dumpType(strval($bool));
    dumpType("$bool");
    dumpType((string) $null);
    dumpType(strval($null));
    dumpType("$null");
    dumpType((string) $enumerated);
    dumpType(strval($enumerated));
    dumpType("$enumerated");
    dumpType((string) $number);
    dumpType(strval($number));
    dumpType("$number");
    dumpType((string) $scalar);
    dumpType(strval($scalar));
    dumpType("$scalar");
    dumpType((string) $mixed);
    dumpType(strval($mixed));
    dumpType("$mixed");
    dumpType((string) $literal);
    dumpType(strval($literal));
    dumpType("$literal");
    dumpType((string) $string);
    dumpType(strval($string));
    dumpType("$string");
    dumpType((string) $empty);
    dumpType(strval($empty));
    dumpType("$empty");
    dumpType((string) $callable);
    dumpType(strval($callable));
    dumpType("$callable");
    dumpType((string) $class);
    dumpType(strval($class));
    dumpType("$class");
}

/**
 * @param int $int
 * @param int<0, max> $nonNegative
 * @param numeric-string $numeric
 * @param float $float
 */
function chains($int, $nonNegative, $numeric, $float): void
{
    echo $numeric;
    dumpType($int . $int . '5');
    dumpType($int . '5' . $nonNegative);
    dumpType($int . ($nonNegative . '5'));
    $assigned = $int;
    $assigned .= $nonNegative . $nonNegative;
    dumpType($assigned);
    $assigned .= '5';
    dumpType($assigned);
    dumpType($numeric . $numeric . '5');
    dumpType($numeric . '5' . $nonNegative);
    dumpType($numeric . ($nonNegative . '5'));
    $assigned = $numeric;
    $assigned .= $nonNegative . $nonNegative;
    dumpType($assigned);
    $assigned .= '5';
    dumpType($assigned);
    dumpType($float . $float . '5');
    dumpType($float . '5' . $nonNegative);
    dumpType($float . ($nonNegative . '5'));
    $assigned = $float;
    $assigned .= $nonNegative . $nonNegative;
    dumpType($assigned);
    $assigned .= '5';
    dumpType($assigned);
}

/**
 * @param int $int
 * @param int<1, 20> $upToTwenty
 * @param int<-5, 5> $signed
 * @param positive-int $positive
 * @param int<0, max> $nonNegative
 * @param int<0, 100> $hundred
 * @param int<0, 1> $bit
 * @param float $float
 * @param numeric-string $numeric
 * @param non-empty-string $nonEmpty
 * @param string $string
 * @param bool $bool
 */
function ranges($int, $upToTwenty, $signed, $positive, $nonNegative, $hundred, $bit, $float, $numeric, $nonEmpty, $string, $bool): void
{
    dumpType($int . $signed);
    dumpType($nonNegative . $positive);
    dumpType($hundred . $bit);
    dumpType($float . $int);
    dumpType($upToTwenty . 'px');
    dumpType($bool . $int);
    dumpType($string . $int);
    dumpType($nonEmpty . $int);
    dumpType($int . $int . $int);
    dumpType('-' . $nonNegative);
    dumpType('' . $int);
    dumpType($numeric . '5e3');
}
