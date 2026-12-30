<?php

declare(strict_types=1);

namespace AnonymousStringableName;

trait ToString
{
    public function __toString(): string
    {
        return '';
    }
}

class Base
{
}

function takesInt(int $i): void
{
}

function check(): void
{
    takesInt(new class {
        public function __toString(): string
        {
            return '';
        }
    });
    takesInt(new class implements \Countable {
        public function count(): int
        {
            return 0;
        }

        public function __toString(): string
        {
            return '';
        }
    });
    takesInt(new class extends Base {
        public function __toString(): string
        {
            return '';
        }
    });
    takesInt(new class {
        use ToString;
    });
    takesInt(new class {
    });
}

trait Nested
{
    use ToString;
}

function nested(): void
{
    takesInt(new class {
        use Nested;
    });
}
