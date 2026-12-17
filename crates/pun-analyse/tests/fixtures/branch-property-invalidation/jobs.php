<?php

declare(strict_types=1);

namespace BranchInvalidation;

use function PHPStan\dumpType;

final class Job
{
    public string $status = 'running';

    public ?Job $next = null;

    public function finish(): void
    {
        $this->status = 'done';
    }

    public function peek(): int
    {
        return 1;
    }
}

function finalStatus(Job $job): ?string
{
    if ($job->status !== 'failed') {
        $job->finish();
    }

    return $job->status === 'failed' ? 'failed' : null;
}

function invalidatedInIf(Job $job): void
{
    if ($job->status !== 'failed') {
        $job->finish();
    }
    dumpType($job->status);
}

function invalidatedInElse(Job $job): void
{
    if ($job->status === 'failed') {
        dumpType($job->status);
    } else {
        $job->finish();
    }
    dumpType($job->status);
}

function keptByUnknownCall(Job $job): void
{
    if ($job->status !== 'failed') {
        $job->peek();
    }
    dumpType($job->status);
}

function narrowedOnBothSides(Job $job): string
{
    if ($job->status === 'failed') {
        dumpType($job->status);
    } elseif ($job->status === 'done') {
        dumpType($job->status);
    } else {
        return 'other';
    }
    dumpType($job->status);

    return $job->status;
}

function assignedInOneBranch(Job $job, bool $flag): void
{
    if ($flag) {
        $job->status = 'done';
    }
    dumpType($job->status);
}

function nullsafe(Job $job): void
{
    if ($job->next?->status !== 'failed') {
        $job->next?->finish();
    }
    dumpType($job->next?->status);
}
