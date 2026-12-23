<?php

namespace RememberedCheckArguments;

use function PHPStan\dumpType;

/** @return list<int>|null */
function fetch(string $key): ?array
{
    return $key === 'a' ? [] : null;
}

/** @phpstan-assert-if-true string $value */
function isText(mixed $value): bool
{
    return is_string($value);
}

/** @phpstan-assert string $value */
function assertText(mixed $value): void
{
    if (!is_string($value)) {
        throw new \InvalidArgumentException();
    }
}

final class JobQueue
{
    /** @var array<string, array<string, mixed>> */
    private array $jobs = [];

    public function queue(string $key): bool
    {
        if (is_array($this->find($key))) {
            return true;
        }
        if ($this->store($key) !== false) {
            return true;
        }
        dumpType($this->find($key));

        return is_array($this->find($key));
    }

    public function inAVariable(string $key): bool
    {
        $job = $this->find($key);
        if (is_array($job)) {
            return true;
        }

        return is_array($job);
    }

    /** @return array<string, mixed>|null */
    private function find(string $key): ?array
    {
        return $this->jobs[$key] ?? null;
    }

    private function store(string $key): int|false
    {
        if (random_int(0, 1) === 1) {
            return false;
        }
        $this->jobs[$key] = ['key' => $key];

        return 1;
    }
}

class Node
{
    public ?string $name = null;
    public static ?string $shared = null;
    public ?Node $next = null;
    public string $label = '';

    /** @phpstan-assert-if-true string $value */
    public function isText(mixed $value): bool
    {
        return is_string($value);
    }

    /** @phpstan-assert-if-true string $value */
    public static function isSharedText(mixed $value): bool
    {
        return is_string($value);
    }

    public function get(): string|int|null
    {
        return 1;
    }

    public static function make(string $key): string|int|null
    {
        return $key;
    }

    public function functionCall(): bool
    {
        if (is_array(fetch('a'))) {
            return true;
        }

        return is_array(fetch('a'));
    }

    public function staticCall(): bool
    {
        if (is_string(self::make('a'))) {
            return true;
        }

        return is_string(self::make('a'));
    }

    public function narrowedProperty(): bool
    {
        if (is_string($this->name)) {
            return true;
        }

        return is_string($this->name);
    }

    public function assignedProperty(): bool
    {
        $this->name = 'a';

        return is_string($this->name);
    }

    public function declaredProperty(): bool
    {
        return is_string($this->label);
    }

    public function readProperty(): bool
    {
        $label = $this->label;

        return $label === 'a' || is_string($this->label);
    }

    public function staticProperty(): bool
    {
        if (is_string(self::$shared)) {
            return true;
        }

        return is_string(self::$shared);
    }

    /** @param array<string, string|int> $values */
    public function offset(array $values): bool
    {
        if (is_string($values['k'])) {
            return true;
        }

        return is_string($values['k']);
    }

    /** @param array{k: string} $values */
    public function declaredOffset(array $values): bool
    {
        return is_string($values['k']);
    }

    /** @phpstan-assert-if-true string $value */
    private function isPrivateText(mixed $value): bool
    {
        return is_string($value);
    }

    public function assertingFunctions(): bool
    {
        if (is_string($this->get())) {
            return true;
        }

        return isText($this->get()) || $this->isText($this->get()) || self::isSharedText($this->get());
    }

    public function assertingInAnIf(): bool
    {
        if (is_string($this->get())) {
            return true;
        }
        if ($this->isPrivateText($this->get())) {
            return true;
        }
        if (isText($this->get())) {
            return true;
        }

        return false;
    }

    public function matchArm(): int
    {
        if (!is_string($this->get())) {
            return 1;
        }

        return match (true) {
            is_string($this->get()) => 1,
            default => 2,
        };
    }

    public function impossibleMatchArm(): int
    {
        if (is_string($this->get())) {
            return 1;
        }

        return match (true) {
            is_string($this->get()) => 1,
            default => 2,
        };
    }

    public function isReady(): bool
    {
        return $this->label !== '';
    }

    public function negatedArgument(): bool
    {
        if ($this->isReady()) {
            return true;
        }

        return is_bool(!$this->isReady());
    }

    public function negatedArgumentOnce(): bool
    {
        return is_bool(!$this->isReady());
    }

    /**
     * @phpstan-assert-if-true string $value
     * @return true
     */
    private function alwaysText(mixed $value): bool
    {
        return true;
    }

    public function assertingAndAlwaysTrue(): bool
    {
        if (is_string($this->get())) {
            return true;
        }

        return $this->alwaysText($this->get());
    }

    public function assertingFunctionsOnAVariable(string $value): bool
    {
        return isText($value) && $this->isText($value) && self::isSharedText($value);
    }

    public function assertingStatement(): void
    {
        if (!is_string($this->get())) {
            return;
        }
        assertText($this->get());
    }

    public function assertingStatementOnAVariable(string $value): void
    {
        assertText($value);
    }

    public function inArray(): bool
    {
        if (!in_array($this->get(), ['a', 'b'], true)) {
            return true;
        }

        return in_array($this->get(), ['c'], true);
    }

    /** @param 'a'|'b' $value */
    public function inArrayOnAVariable(string $value): bool
    {
        return in_array($value, ['c'], true);
    }

    public function identical(): bool
    {
        if ($this->get() !== null) {
            return true;
        }

        return $this->get() === null;
    }

    /** @return list<bool> */
    public function objects(): array
    {
        if (!$this->next instanceof Node) {
            return [];
        }

        return [is_object($this->next), is_a($this->next, Node::class), property_exists($this->next, 'name')];
    }

    public function methodExists(): bool
    {
        if (!$this->next instanceof Node) {
            return false;
        }

        return method_exists($this->next, 'get');
    }
}

/** @template T */
class Box
{
    /** @var T */
    public mixed $value;
    public ?string $label = null;

    /** @param T $value */
    public function __construct(mixed $value)
    {
        $this->value = $value;
    }
}

final class Boxes
{
    public string $first = '';

    /** @param Box<string> $box */
    public function templateProperty(Box $box): bool
    {
        return is_string($box->value);
    }

    /** @param Box<string> $box */
    public function plainProperty(Box $box): bool
    {
        if (is_string($box->label)) {
            return true;
        }

        return is_string($box->label);
    }

    public function dynamicProperty(string $name): bool
    {
        if ($name !== 'first') {
            return false;
        }

        return is_string($this->{$name});
    }
}
