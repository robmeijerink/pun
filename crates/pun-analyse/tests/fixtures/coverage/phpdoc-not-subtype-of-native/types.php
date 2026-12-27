<?php

declare(strict_types=1);

namespace PhpdocNotSubtypeOfNative;

interface Arrayable {}
class Base {}
class Child extends Base {}

class Validator
{
    /**
     * @param array|Arrayable $values
     */
    public function union(array|string $values): void
    {
        \PHPStan\dumpType($values);
    }

    /**
     * @param int $value
     */
    public function scalar(float $value): void
    {
        \PHPStan\dumpType($value);
    }

    /**
     * @param mixed $value
     */
    public function mixed(string $value): void
    {
        \PHPStan\dumpType($value);
    }

    /**
     * @param Child $value
     */
    public function subclass(Base $value): void
    {
        \PHPStan\dumpType($value);
    }

    /**
     * @param list<int>|null $value
     */
    public function nullable(?array $value): void
    {
        \PHPStan\dumpType($value);
    }

    /**
     * @return int
     */
    public function returns(): string
    {
        return 'a';
    }

    public function caller(): void
    {
        \PHPStan\dumpType($this->returns());
    }
}
