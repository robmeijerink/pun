<?php

// PHP reads class names in any case, and PHPStan sees each of these calls; Rector compares the names as written and
// removes the methods, which every class here calls.
final class PunParamCase
{
    public function run(PUNPARAMCASE $other): int
    {
        return $other->counted();
    }

    private function counted(): int
    {
        return 1;
    }
}

final class PunArrowCase
{
    public function run(array $all): array
    {
        return array_map(fn (punarrowcase $one): int => $one->counted(), $all);
    }

    private function counted(): int
    {
        return 1;
    }
}

final class PunStaticCase
{
    public static function run(): int
    {
        return punstaticcase::counted();
    }

    private static function counted(): int
    {
        return 1;
    }
}

final class PunNewCase
{
    public static function run(): int
    {
        return (new PUNNEWCASE())->counted();
    }

    private function counted(): int
    {
        return 1;
    }
}

final class PunTraitCase
{
    use PunCallsCounted;

    private static function counted(): int
    {
        return 1;
    }
}

trait PunCallsCounted
{
    public function run(): int
    {
        return PUNTRAITCASE::counted();
    }
}
-----
<?php

// PHP reads class names in any case, and PHPStan sees each of these calls; Rector compares the names as written and
// removes the methods, which every class here calls.
final class PunParamCase
{
    public function run(PUNPARAMCASE $other): int
    {
        return $other->counted();
    }

    private function counted(): int
    {
        return 1;
    }
}

final class PunArrowCase
{
    public function run(array $all): array
    {
        return array_map(fn (punarrowcase $one): int => $one->counted(), $all);
    }

    private function counted(): int
    {
        return 1;
    }
}

final class PunStaticCase
{
    public static function run(): int
    {
        return punstaticcase::counted();
    }

    private static function counted(): int
    {
        return 1;
    }
}

final class PunNewCase
{
    public static function run(): int
    {
        return (new PUNNEWCASE())->counted();
    }

    private function counted(): int
    {
        return 1;
    }
}

final class PunTraitCase
{
    use PunCallsCounted;

    private static function counted(): int
    {
        return 1;
    }
}

trait PunCallsCounted
{
    public function run(): int
    {
        return PUNTRAITCASE::counted();
    }
}
