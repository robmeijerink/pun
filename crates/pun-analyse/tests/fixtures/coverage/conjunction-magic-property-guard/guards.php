<?php

declare(strict_types=1);

namespace ConjunctionMagicPropertyGuard;

use function PHPStan\dumpType;

enum Step: string
{
    case Submit = 'submit';
    case Approve = 'approve';
    case Apply = 'apply';
}

/**
 * @property ?string $tagged
 */
final class Magic
{
    public ?string $declared = null;

    public function __get(string $name): mixed
    {
        return $name;
    }
}

final class Flow
{
    public function thrown(Magic $magic, Step $step, string $hash): string
    {
        if ($step !== Step::Submit && $magic->hash !== $hash) {
            throw new \RuntimeException('changed');
        }
        if ($step === Step::Submit) {
            return 'submitted';
        } elseif ($step === Step::Approve) {
            return 'approved';
        }

        return 'applied';
    }

    public function returned(Magic $magic, ?int $step, string $hash): ?int
    {
        if ($step !== null && $magic->hash !== $hash) {
            return 0;
        }
        dumpType($step);
        if ($step !== null) {
            dumpType($step);
        }

        return $step;
    }

    public function notNull(Magic $magic, ?int $step): ?int
    {
        if ($step !== null && $magic->hash !== null) {
            return 0;
        }
        if ($step !== null) {
            dumpType($step);
        }

        return $step;
    }

    public function swapped(Magic $magic, ?int $step, string $hash): ?int
    {
        if ($magic->hash !== $hash && $step !== null) {
            return 0;
        }
        if ($step !== null) {
            dumpType($step);
        }

        return $step;
    }

    public function negatedDisjunction(Magic $magic, ?int $step, string $hash): ?int
    {
        if (! ($step === null || $magic->hash === $hash)) {
            return 0;
        }
        if ($step !== null) {
            dumpType($step);
        }

        return $step;
    }

    /** @param list<Magic> $others */
    public function afterClosure(Magic $magic, ?int $step, array $others, string $hash): ?int
    {
        if ($step !== null && array_filter($others, fn (Magic $magic): bool => $magic->declared !== null) !== [] && $magic->hash !== $hash) {
            return 0;
        }
        if ($step !== null) {
            dumpType($step);
        }

        return $step;
    }

    public function tagged(Magic $magic, ?int $step, string $hash): ?int
    {
        if ($step !== null && $magic->tagged !== $hash) {
            return 0;
        }
        if ($step !== null) {
            dumpType($step);
            dumpType($magic->tagged);
        }

        return $step;
    }

    public function declared(Magic $magic, ?int $step): ?int
    {
        if ($step !== null && $magic->declared !== null) {
            return 0;
        }
        if ($magic->declared !== null) {
            dumpType($step);
        }

        return $step;
    }
}
