<?php

declare(strict_types=1);

namespace AssertMemberObjects;

use function PHPStan\dumpType;

/**
 * Laravel's filled().
 *
 * @phpstan-assert-if-true !=null|'' $value
 * @phpstan-assert-if-false !=numeric|bool $value
 */
function filled(mixed $value): bool
{
    return $value !== null && $value !== '';
}

/**
 * Laravel's blank().
 *
 * @phpstan-assert-if-false !=null|'' $value
 * @phpstan-assert-if-true !=numeric|bool $value
 */
function blank(mixed $value): bool
{
    return $value === null || $value === '';
}

/** @phpstan-assert-if-true string $value */
function isText(mixed $value): bool
{
    return is_string($value);
}

/** @phpstan-assert !null $value */
function assertNotNull(mixed $value): void
{
    if ($value === null) {
        throw new \LogicException();
    }
}

final class Address
{
    public ?string $zip = null;
}

final class Customer
{
    public ?string $code = null;

    public string $name = '';

    public ?Address $address = null;

    /** @phpstan-pure */
    public function code(): ?string
    {
        return $this->code;
    }
}

final class Order
{
    public ?Customer $customer = null;
}

// shipfastlabs/pun#502
function check(Order $order): string
{
    $customer = $order->customer;
    if (! filled($customer->code)) {
        return "{$customer->name}: no code";
    }

    return 'ok';
}

function property(?Customer $customer): void
{
    if (! filled($customer->code)) {
        dumpType($customer);
    }

    if (blank($customer->code)) {
        dumpType($customer);
    }
}

function nullsafeProperty(?Customer $customer): void
{
    if (filled($customer?->code)) {
        dumpType($customer);
    } else {
        dumpType($customer);
    }

    if (blank($customer?->code)) {
        dumpType($customer);
    } else {
        dumpType($customer);
    }
}

function chain(?Customer $customer): void
{
    if (filled($customer?->address?->zip)) {
        dumpType($customer);
    } else {
        dumpType($customer);
    }
}

function method(?Customer $customer): void
{
    if (filled($customer?->code())) {
        dumpType($customer);
    } else {
        dumpType($customer);
    }

    if (isText($customer?->code())) {
        dumpType($customer);
    } else {
        dumpType($customer);
    }
}

function logic(?Customer $customer, bool $flag): void
{
    $and = ! filled($customer?->code) && dumpType($customer);
    $or = filled($customer?->code) || dumpType($customer);
    $ternary = filled($customer?->code) ? dumpType($customer) : dumpType($customer);
}

// The member's own assertion is negated with the object's: null, or a Customer whose name is not a string.
function negatable(?Customer $customer): void
{
    if (isText($customer?->name)) {
        dumpType($customer);
    } else {
        dumpType($customer);
    }
}

function unconditional(?Customer $customer): void
{
    assertNotNull($customer?->code);
    dumpType($customer);
}
