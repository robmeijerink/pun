<?php

final class PunArrowParam
{
    public function run(array $all): array
    {
        return array_map(fn (self $one): int => $one->counted(), $all);
    }

    private function counted(): int
    {
        return 1;
    }
}

final class PunArrowCarry
{
    public static function run(array $all): self
    {
        return array_reduce($all, fn (self $carry, self $one): self => $carry->plus($one), new self);
    }

    private function plus(self $other): self
    {
        return $other;
    }
}

final class PunClosureParam
{
    public function run(array $all): array
    {
        return array_map(function (self $one): int {
            return $one->counted();
        }, $all);
    }

    private function counted(): int
    {
        return 1;
    }
}

final class PunPromotedProperty
{
    public function __construct(public ?self $inside = null)
    {
    }

    public function run(): int
    {
        return $this->inside === null ? 0 : $this->inside->counted();
    }

    private function counted(): int
    {
        return 1;
    }
}

final class PunNullsafeProperty
{
    public function __construct(public ?self $inside = null)
    {
    }

    public function run(): ?int
    {
        return $this->inside?->counted();
    }

    private function counted(): int
    {
        return 1;
    }
}

final class PunNullsafeChain
{
    public function __construct(public ?self $inside = null)
    {
    }

    public function run(): ?int
    {
        return $this->inside?->inside?->counted();
    }

    private function counted(): int
    {
        return 1;
    }
}

final class PunDeclaredProperty
{
    private ?self $inside = null;

    public function run(): int
    {
        return $this->inside === null ? 0 : $this->inside->counted();
    }

    private function counted(): int
    {
        return 1;
    }
}

final class PunRequiredProperty
{
    public function __construct(public self $inside)
    {
    }

    public function run(): int
    {
        return $this->inside->counted();
    }

    private function counted(): int
    {
        return 1;
    }
}
