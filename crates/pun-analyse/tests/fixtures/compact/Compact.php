<?php

declare(strict_types=1);

/** @return array{count: int, label: string} */
function summary(int $count, string $label): array
{
    \PHPStan\dumpType(compact('count', 'label'));

    return compact('count', 'label');
}

/** @return array{count: int, label: string} */
function maybe(bool $flag, int $count): array
{
    if ($flag) {
        $label = 'x';
    }
    \PHPStan\dumpType(compact('count', ['label'], 'missing'));

    return compact('count', 'label');
}

function dynamic(string $name, int $count): void
{
    \PHPStan\dumpType(compact($name, 'count'));
}
