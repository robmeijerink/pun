<?php

use Pest\Arch\Contracts\ArchExpectation;
use Pest\Expectations\HigherOrderExpectation;
use Pest\Mixins\Expectation as Assertions;
use function PHPStan\dumpType;

/** @param list<string> $items */
function chains(?string $text, array $items): void
{
    expect($text)->not->toContain('b')->not->toContain('c');
    dumpType(expect($text)->toBe('a'));
    expect($text)->toBe('a')->not->toBe('b');
    dumpType(expect($text)->not->toBe('a'));
    dumpType(expect($text)->toBe('a')->toContain('a')->not->toBe('b')->and(3));
    dumpType(expect($items)->toHaveCount(1)->each);
    expect($text)->toBe('a')->missing();
    echo expect($text)->toBe('a')->missing;
}

/** @param Assertions<string> $assertions */
function called_on_the_mixin(Assertions $assertions): void
{
    dumpType($assertions->toBe('a'));
    dumpType($assertions->not);
    dumpType($assertions->and(3));
    dumpType(expect(1)->each->toBe(1));
    dumpType(expect(1)->each->toBe(1)->not);
}

/** @param HigherOrderExpectation<Pest\Expectation<string>, int> $higher */
function other_expectations(ArchExpectation $arch, HigherOrderExpectation $higher, ?string $text): void
{
    dumpType($arch->not);
    dumpType($arch->not->toBe('a'));
    dumpType($arch->ignoring('App')->not);
    dumpType(expect($text)->toUseStrictTypes()->not->toBe('a'));
    echo $arch->missing;
    echo $higher->missing;
}
