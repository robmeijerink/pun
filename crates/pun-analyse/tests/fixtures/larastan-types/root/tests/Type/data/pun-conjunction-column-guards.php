<?php

declare(strict_types=1);

namespace PunConjunctionColumnGuards;

use Illuminate\Database\Eloquent\Model;

use function PHPStan\Testing\assertType;

enum Step: string
{
    case Submit = 'submit';
    case Approve = 'approve';
    case Reject = 'reject';
    case Apply = 'apply';
}

final class PunReview extends Model
{
    public ?string $declared = null;

    protected $table = 'pun_reviews';

    public function getSummaryAttribute(): ?string
    {
        return $this->declared;
    }

    public function getOwnerAttribute(): \stdClass
    {
        return new \stdClass();
    }

    public function proposalHash(): string
    {
        return 'x';
    }
}

function flow(PunReview $review, Step $step): string
{
    if ($step === Step::Reject) {
        return 'rejected';
    }
    if ($step !== Step::Submit && $review->review_hash !== $review->proposalHash()) {
        throw new \RuntimeException('changed');
    }
    if ($step === Step::Submit) {
        return 'submitted';
    } elseif ($step === Step::Approve) {
        return 'approved';
    }

    return 'applied';
}

function column(PunReview $review, int|string|null $step): string
{
    if ($step !== null && $review->review_hash !== $review->proposalHash()) {
        throw new \RuntimeException('changed');
    }
    assertType('int|string|null', $step);
    assertType('string|null', $review->review_hash);
    if ($step === null) {
        return 'none';
    } elseif (is_int($step)) {
        assertType('int', $step);
        assertType('string', $review->review_hash);

        return 'int';
    }
    assertType('string', $step);

    return $step;
}

function columnNotNull(PunReview $review, ?int $step): ?int
{
    if ($step !== null && $review->review_hash !== null) {
        return 0;
    }
    assertType('int|null', $step);
    if ($step !== null) {
        assertType('int', $step);
        assertType('null', $review->review_hash);
    }
    if ($review->review_hash !== null) {
        assertType('null', $step);
    }

    return $step;
}

function columnNull(PunReview $review, ?int $step): ?int
{
    if ($step !== null && $review->review_hash === null) {
        return 0;
    }
    if ($step !== null) {
        assertType('int', $step);
        assertType('string', $review->review_hash);
    }
    if ($review->review_hash === null) {
        assertType('null', $step);
    }

    return $step;
}

function columnTruthy(PunReview $review, ?int $step): ?int
{
    if ($step !== null && $review->review_hash) {
        return 0;
    }
    if ($step !== null) {
        assertType('int', $step);
        assertType("''|'0'|null", $review->review_hash);
    }
    if ($review->review_hash) {
        assertType('null', $step);
    }

    return $step;
}

function columnSet(PunReview $review, ?int $step): ?int
{
    if ($step !== null && isset($review->review_hash)) {
        return 0;
    }
    if ($step !== null) {
        assertType('int', $step);
        assertType('string|null', $review->review_hash);
    }

    return $step;
}

function accessorAlwaysTrue(PunReview $review, ?int $step): ?int
{
    if ($step !== null && $review->owner) {
        return 0;
    }
    if ($step !== null) {
        assertType('int', $step);
        assertType('stdClass', $review->owner);
    }

    return $step;
}

function columnFirst(PunReview $review, ?int $step): ?int
{
    if ($review->review_hash !== 'x' && $step !== null) {
        return 0;
    }
    if ($step !== null) {
        assertType('int', $step);
        assertType("'x'", $review->review_hash);
    }

    return $step;
}

function accessor(PunReview $review, ?int $step, string $hash): ?int
{
    if ($step !== null && $review->summary !== $hash) {
        return 0;
    }
    if ($step !== null) {
        assertType('int', $step);
        assertType('string', $review->summary);
    }

    return $step;
}

function declared(PunReview $review, ?int $step, string $hash): ?int
{
    if ($step !== null && $review->declared !== $hash) {
        return 0;
    }
    if ($step !== null) {
        assertType('int', $step);
        assertType('string', $review->declared);
    }

    return $step;
}
