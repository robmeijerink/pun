<?php

namespace Lib;

/**
 * @phpstan-type Original int
 */
class Replaced
{
    /** @param Original $value */
    public function original($value): void {}

    public function stubbed($value): void {}

    public function generic($value): void {}
}

/**
 * @phpstan-type Kept int
 */
class Undocumented
{
    /** @param Kept $value */
    public function original($value): void {}

    public function stubbed($value): void {}
}

class Child extends Replaced
{
}

/** @phpstan-import-type Stubbed from Replaced */
class Importer
{
    /** @param Stubbed $value */
    public function imported($value): void {}
}

/**
 * @phpstan-type Same int
 */
class Redefined
{
    /** @param Same $value */
    public function original($value): void {}
}
