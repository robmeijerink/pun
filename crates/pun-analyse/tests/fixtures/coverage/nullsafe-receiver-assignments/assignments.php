<?php

declare(strict_types=1);

namespace NullsafeReceiverAssignments;

use function PHPStan\dumpType;

final class Board
{
    public int $id = 1;

    public function isMonthly(): bool
    {
        return $this->id > 1;
    }

    public function next(): ?Board
    {
        return $this->id > 1 ? $this : null;
    }

    public function accepts(mixed $value): bool
    {
        return $value !== null;
    }
}

final class Boards
{
    // shipfastlabs/pun#505
    public function monthly(?int $id): ?int
    {
        if ($id !== null && ($board = $this->find($id))?->isMonthly()) {
            return $board->id;
        }

        return null;
    }

    public function truthy(int $id, bool $flag): void
    {
        if (($board = $this->find($id))?->isMonthly()) {
            dumpType($board);
        }

        if ($flag && ($second = $this->find($id))?->next()?->isMonthly()) {
            dumpType($second);
        }

        if (! $flag || ! ($third = $this->find($id))?->isMonthly()) {
            return;
        }

        dumpType($third);
    }

    public function expressions(int $id, bool $flag): void
    {
        $and = $flag && ($a = $this->find($id))?->isMonthly() && dumpType($a);
        $or = ! ($b = $this->find($id))?->isMonthly() || dumpType($b);
        $ternary = ($c = $this->find($id))?->isMonthly() ? dumpType($c) : null;

        while ($flag && ($d = $this->find($id))?->isMonthly()) {
            dumpType($d);
            break;
        }
    }

    // The call may have been skipped on the null receiver, or not have been reached at all.
    public function falsey(int $id, bool $flag): void
    {
        if (($board = $this->find($id))?->isMonthly()) {
            echo 1;
        } else {
            dumpType($board);
        }

        if ($flag && ($second = $this->find($id))?->isMonthly()) {
            echo 1;
        } else {
            dumpType($second);
        }

        if ($flag || ($third = $this->find($id))?->isMonthly()) {
            dumpType($third);
        }
    }

    public function after(int $id): void
    {
        $monthly = ($board = $this->find($id))?->isMonthly();
        dumpType($board);
    }

    // An argument runs only where the receiver is not null.
    public function argument(?Board $board, int $id): void
    {
        if ($board?->accepts($value = $id)) {
            echo 1;
        }

        dumpType($value);

        if ($value === null) {
            dumpType($value);
        }
    }

    private function find(int $id): ?Board
    {
        return $id > 0 ? new Board() : null;
    }
}
