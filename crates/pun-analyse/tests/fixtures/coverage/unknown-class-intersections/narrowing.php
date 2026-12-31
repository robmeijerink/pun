<?php

namespace UnknownClassIntersections;

use Vendor\Post;
use Vendor\Record;
use Vendor\Third;

use function PHPStan\dumpNativeType;
use function PHPStan\dumpType;

class Known
{
    public ?Record $record = null;

    public string $name = '';
}

class Child extends Known {}

class Other {}

class Extending extends Record {}

final class Sealed {}

interface Contract {}

interface Second {}

enum Suit: string
{
    case Hearts = 'h';
}

final class Narrowing
{
    public Record $record;

    /** @var array<string, Record> */
    public array $records = [];

    public function asserted(Record $record): void
    {
        assert($record instanceof Post);
        dumpType($record);
        dumpNativeType($record);
        $changed = $record->status !== 'draft';
        dumpType($changed);

        if ($changed) {
            echo 'changed';
        }
    }

    public function returnsEarly(Record $record): void
    {
        if (! $record instanceof Post) {
            dumpType($record);

            return;
        }

        dumpType($record);
        $record->save();
    }

    public function toKnownTypes(Record $record): void
    {
        if ($record instanceof Known) {
            dumpType($record);
        } else {
            dumpType($record);
        }

        if ($record instanceof Sealed) {
            dumpType($record);
        }

        if ($record instanceof Contract) {
            dumpType($record);
        }

        if ($record instanceof Suit) {
            dumpType($record);
        }

        if ($record instanceof static) {
            dumpType($record);
        }

        if ($record instanceof \Countable) {
            dumpType($record);
        }
    }

    public function unions(?Record $nullable, Record|Known $either, Record $record): void
    {
        if ($nullable instanceof Post) {
            dumpType($nullable);
        } else {
            dumpType($nullable);
        }

        if ($either instanceof Post) {
            dumpType($either);
        } else {
            dumpType($either);
        }

        if ($record instanceof Post || $record instanceof Third) {
            dumpType($record);
        } else {
            dumpType($record);
        }
    }

    public function chains(Record $record, Known $known, Suit $suit): void
    {
        if ($record instanceof Post && $record instanceof Third) {
            dumpType($record);
        }

        if ($record instanceof Known && $record instanceof Child) {
            dumpType($record);
        }

        if ($record instanceof Contract && $record instanceof Second) {
            dumpType($record);
        }

        if ($record instanceof Suit && $record instanceof Post) {
            dumpType($record);
        }

        if ($known instanceof Post && $known instanceof Third) {
            dumpType($known);
        }

        if ($suit instanceof Post) {
            dumpType($suit);
        }
    }

    public function receivers(Known $known): void
    {
        if ($this->record instanceof Post) {
            dumpType($this->record);
        }

        if ($this->records['a'] instanceof Post) {
            dumpType($this->records['a']);
        }

        if ($known->record instanceof Post) {
            dumpType($known->record);
        }
    }

    /**
     * @template T of Record
     *
     * @param  T  $template
     * @param  class-string<Record>  $class
     * @param  Record<int>  $generic
     */
    public function documented($template, string $class, $generic): void
    {
        if ($template instanceof Post) {
            $template->save();
        }

        if (is_a($class, Post::class, true)) {
            dumpType($class);
        }

        if ($generic instanceof Post) {
            dumpType($generic);
        }
    }

    /** The branches of a check join to the type before it, so a run of checks doesn't multiply the union. */
    public function joins(Record $record, Record $parent): void
    {
        if ($record instanceof Post) {
            dumpType($record);
        }

        dumpType($record);

        if ($parent instanceof Extending) {
            dumpType($parent);
        }

        if (! $record instanceof Post) {
            return;
        }

        if ($record instanceof Third) {
            dumpType($record);
        }

        dumpType($record);

        if ($record instanceof Known) {
            dumpType($record);
        }

        dumpType($record);
    }

    /** @param  Record|string  $record */
    public function object($record, object $other): void
    {
        if (is_string($record)) {
            $record = $other;
        }

        if ($record instanceof Record) {
            $record->save();
        }

        if ($record instanceof Extending) {
            dumpType($record);
        }
    }

    public function members(Record $record): void
    {
        if ($record instanceof Known) {
            dumpType($record->record);
            dumpType($record->name);
        }
    }

    public function classNames(Known $known, Record $record): void
    {
        if ($known::class === Post::class) {
            echo 'post';
        }

        if ($record instanceof Post && $record::class === Post::class) {
            echo 'post';
        }

        if ($record instanceof Known && $record::class === Child::class) {
            echo 'child';
        }

        if ($record instanceof Known && $record::class === Other::class) {
            echo 'other';
        }

        if ($known::class === Other::class) {
            echo 'other';
        }
    }

    /** Classes that exist and are unrelated still never meet, with or without a missing class beside them. */
    public function neverMeet(Known $known, Record $record, Contract $contract): void
    {
        if ($known instanceof Sealed) {
            dumpType($known);
        }

        if ($known instanceof Other) {
            dumpType($known);
        }

        if ($contract instanceof Sealed) {
            dumpType($contract);
        }

        if ($record instanceof Known && $record instanceof Other) {
            dumpType($record);
        }

        if ($record instanceof Post && $record instanceof Known && $record instanceof Sealed) {
            dumpType($record);
        }

        if ($known instanceof Post && $known instanceof Sealed) {
            dumpType($known);
        }
    }
}
