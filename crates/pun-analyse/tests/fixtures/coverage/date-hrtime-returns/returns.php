<?php

declare(strict_types=1);

namespace DateHrtimeReturns;

use function PHPStan\dumpType;

function firstDayOfNextYear(int $timestamp): string
{
    return (date('Y', $timestamp) + 1) . '-01-01';
}

final class Timer
{
    private int $startedAt = 0;

    public function start(): void
    {
        $this->startedAt = hrtime(true);
    }

    public function elapsed(): int
    {
        return hrtime(true) - $this->startedAt;
    }
}

function types(int $timestamp, string $format, bool $asNumber): void
{
    dumpType(date('Y', $timestamp));
    dumpType(date('n'));
    dumpType(date('Y-m-d'));
    dumpType(date('u'));
    dumpType(date('v'));
    dumpType(date('D, d M Y'));
    dumpType(date($format));
    dumpType(date_format(new \DateTime(), 'u'));
    dumpType(hrtime(true));
    dumpType(hrtime());
    dumpType(hrtime(false));
    dumpType(hrtime($asNumber));
}

/** @return array{int, int} */
function pair(): array
{
    // hrtime() without true is never a number
    return hrtime();
}
