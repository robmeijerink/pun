<?php

namespace PhpDocNotCertain;

class P { public function yes(): bool { return true; } }
class Q { public int $x = 1; }

class User
{
    /** @return P */
    public function p() { return new P(); }
    /** @return true */
    public function yes() { return true; }
    /** @return true */
    public function nyes(): bool { return true; }
    public function native(): P { return new P(); }
    public function always(): true { return true; }
}

function one(User $u, bool $b): void
{
    if ($u->p()) { echo 1; }
    if (!$u->p()) { echo 1; }
    if ($u->yes()) { echo 2; }
    if ($u->nyes()) { echo 3; }
    if (!$u->nyes()) { echo 4; }
    echo $u->nyes() ? 5 : 6;
    if ($b) { echo 7; } elseif ($u->nyes()) { echo 8; }
}

function two(User $u, bool $b): void
{
    if ($u->native()) { echo 1; }
    if (!$u->native()) { echo 1; }
    if ($u->always()) { echo 3; }
    if (!$u->always()) { echo 4; }
    echo $u->always() ? 5 : 6;
    echo $u->always() && $b ? 5 : 6;
    echo $b && $u->always() ? 5 : 6;
    echo $u->always() || $b ? 5 : 6;
    echo $b || $u->always() ? 5 : 6;
    $x = $u->always() xor $b;
    if ($b) { echo 7; } elseif ($u->always()) { echo 8; }
    do { echo 10; } while (!$u->always());
    echo match (true) { $u->always() => 1, default => 2 };
}

function three(User $u, P $p, bool $b, int $i, ?P $n): void
{
    if ($n instanceof P && $n->yes()) { echo 1; }
    if ($n === null || $n) { echo 2; }
    if ($b) { if ($b) { echo 6; } }
    if ($n) { if ($n) { echo 6; } }
    if ($n) { echo !$n ? 1 : 2; }
    if (!$n) { return; }
    if ($n) { echo 7; }
    $k = $p;
    if ($k && $b) { echo 8; }
    $z = new P();
    if ($z) { echo 9; }
    $s = 'a';
    if ($s) { echo 10; }
    if ([1]) { echo 10; }
}

/**
 * @param P $p
 * @param non-empty-string $s
 * @param positive-int $i
 * @param P|null $n
 * @param non-empty-array<string> $a
 */
function four($p, string $s, int $i, $n, array $a, bool $b): void
{
    if ($p instanceof P) { echo 1; }
    if ($p) { echo 1; }
    if ($p instanceof Q && $b) { echo 1; }
    if ($b && $p instanceof Q) { echo 1; }
    if ($s) { echo 2; }
    if (!$s) { echo 2; }
    if ($b && $s) { echo 2; }
    if ($i) { echo 3; }
    if ($i > 0) { echo 3; }
    if ($i > 0 && $b) { echo 3; }
    if ($a) { echo 4; }
    echo $a ? 1 : 2;
    if ($n === null || $n instanceof P) { echo 6; }
    if ($n !== null && !$n instanceof P) { echo 6; }
    if (is_object($p) && $b) { echo 7; }
    if ($a === [] || $b) { echo 8; }
    if ($s !== '' && $s !== '') { echo 9; }
    if (!$p instanceof P) { return; }
}

class Shape
{
    /** @return P */
    public function p() { return new P(); }
    /** @phpstan-assert-if-true P $value */
    public static function isP(mixed $value): bool { return $value instanceof P; }
}

function documentedOperands(Shape $s, ?Shape $m, bool $b): void
{
    $k = $s->p();
    if (! $k instanceof P && ! $b) { echo 1; }
    $j = $m?->p();
    if ($j instanceof Q && $j->x) { echo 2; }
    $q = ['x' => $j instanceof Q && $b];
    if ($b && Shape::isP($s->p())) { echo 3; }
}

/** @param int<1, 2> $i */
function documentedSubject(int $i): string
{
    return match ($i) { 1 => 'a', 2 => 'b' };
}
