<?php

declare(strict_types=1);

namespace RequireExtendsUnions;

use LogicException;

use function PHPStan\dumpType;

/**
 * @phpstan-require-extends Tag
 */
interface TagContract
{
}

class Tag implements TagContract
{
    /** @return TagContract|Tag */
    public static function create(): TagContract
    {
        return new self();
    }

    /** @return Tag|TagContract */
    public static function make(): TagContract
    {
        return new self();
    }
}

function createTag(): Tag
{
    $tag = Tag::create();
    dumpType($tag);

    if (!$tag instanceof Tag) {
        throw new LogicException('Expected a Tag.');
    }

    return $tag;
}

interface Plain
{
}

class PlainTag implements Plain
{
}

/**
 * @param TagContract|Tag $first
 * @param Tag|TagContract $second
 * @param Plain|PlainTag $plain
 */
function unions($first, $second, $plain, TagContract $contract): void
{
    dumpType($first);
    dumpType($second);
    dumpType($plain);
    dumpType(Tag::make());
    // narrowing the contract by the class it requires is still always true
    if ($contract instanceof Tag) {
        dumpType($contract);
    }
}
