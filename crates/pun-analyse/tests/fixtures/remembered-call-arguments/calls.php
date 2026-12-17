<?php

declare(strict_types=1);

namespace App;

final class Box
{
    public bool $open = false;
}

final class Shelf
{
    /** @param array<string, Box> $boxes */
    public function __construct(private array $boxes) {}

    public function get(string $name): ?Box
    {
        return $this->boxes[$name] ?? null;
    }

    public function clear(): void
    {
        $this->boxes = [];
    }

    /** @param list<object> $items */
    public function functionCall(array $items): bool
    {
        return reset($items) instanceof Box && reset($items)->open;
    }

    public function methodCall(string $name): bool
    {
        return $this->get($name) instanceof Box && $this->get($name)->open;
    }

    /** @param \Closure(): ?Box $box */
    public function closureCall(\Closure $box): bool
    {
        return $box() instanceof Box && $box()->open;
    }

    /** @param \Closure(string): ?Box $box */
    public function closureArgument(\Closure $box, string $name): bool
    {
        return $box($name) instanceof Box && $box($name)->open;
    }

    public function keptAcrossStatements(string $name, Shelf $other): bool
    {
        if (!$this->get($name) instanceof Box) {
            return false;
        }
        $other->clear();

        return $this->get($name)->open;
    }

    /**
     * @param list<object> $items
     * @param list<object> $other
     */
    public function functionArgumentAssigned(array $items, array $other): bool
    {
        if (!reset($items) instanceof Box) {
            return false;
        }
        $items = $other;

        return reset($items)->open === true;
    }

    /** @param list<object> $items */
    public function functionArgumentSorted(array $items): bool
    {
        if (!reset($items) instanceof Box) {
            return false;
        }
        usort($items, static fn (object $a, object $b): int => 0);

        return reset($items)->open === true;
    }

    public function methodArgumentAssigned(string $name, string $other): bool
    {
        return $this->get($name) instanceof Box && ($name = $other) !== '' && $this->get($name)->open;
    }

    public function referenceWritten(string $name, string $other): bool
    {
        if (!$this->get($name) instanceof Box) {
            return false;
        }
        $alias = &$name;
        $alias = $other;

        return $this->get($name)->open;
    }

    public function otherArgument(string $name, string $other): bool
    {
        return $this->get($name) instanceof Box && $this->get($other)->open;
    }

    public function receiverChanged(string $name): bool
    {
        if (!$this->get($name) instanceof Box) {
            return false;
        }
        $this->clear();

        return $this->get($name)->open;
    }

    /**
     * @param \Closure(): ?Box $box
     * @param \Closure(): ?Box $other
     */
    public function closureAssigned(\Closure $box, \Closure $other): bool
    {
        return $box() instanceof Box && ($box = $other) !== $other && $box()->open;
    }
}
