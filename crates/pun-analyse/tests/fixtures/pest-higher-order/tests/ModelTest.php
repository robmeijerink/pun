<?php

declare(strict_types=1);

use Illuminate\Database\Eloquent\Model;

use function PHPStan\dumpType;

/** @property int $documented */
final class Order extends Model {}

/** @param Order|null $found what `Order::find($id)` returns */
function reads_the_attributes_of_a_found_model(?Order $found, Order $order): void
{
    expect($found)->status->toBe('paid');
    dumpType(expect($found)->status);
    dumpType(expect($found)->note);
    dumpType(expect($found)->documented);
    dumpType(expect($order)->status);
    dumpType(expect($order)->status->toBe('paid')->note);
    dumpType(expect($order)->missing);
}
