<?php

// The method is called on a property of another instance of the class; PHPStan sees the call, Rector removes it.
final class PunOtherInstanceProperty
{
    public function __construct(public ?self $inside = null)
    {
    }

    public static function run(self $from): int
    {
        return $from->inside === null ? 0 : $from->inside->counted();
    }

    private function counted(): int
    {
        return 1;
    }
}
-----
<?php

// The method is called on a property of another instance of the class; PHPStan sees the call, Rector removes it.
final class PunOtherInstanceProperty
{
    public function __construct(public ?self $inside = null)
    {
    }

    public static function run(self $from): int
    {
        return $from->inside === null ? 0 : $from->inside->counted();
    }

    private function counted(): int
    {
        return 1;
    }
}
