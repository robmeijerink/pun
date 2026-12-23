<?php

namespace ArrayShapeUnions;

use function PHPStan\dumpType;

/**
 * @param list<array{id: string, a: int}> $first
 * @param list<array{id: string, b: int}> $second
 * @return list<array{id: string, a: int}|array{id: string, b: int}>
 */
function pick(bool $useFirst, array $first, array $second): array
{
    $rows = $useFirst ? $first : $second;
    dumpType($rows);

    return $rows;
}

/**
 * @phpstan-type First array{id: string, a: int}
 * @phpstan-type Second array{id: string, b: int}
 * @phpstan-type Row First|Second
 */
final class Rows
{
    /**
     * @param list<Row> $rows
     * @return array<string, Row>
     */
    public function index(array $rows): array
    {
        dumpType($rows);
        $indexed = [];
        foreach ($rows as $row) {
            $indexed[$row['id']] = $row;
        }
        dumpType($indexed);

        return $indexed;
    }
}

final class Pairs
{
    /**
     * two more required keys stay apart
     *
     * @param list<array{id: string}> $a
     * @param list<array{id: string, b: int, c: int}> $b
     */
    public function pair0(bool $c, array $a, array $b): int
    {
        $rows = $c ? $a : $b;
        dumpType($rows);

        return count($rows);
    }

    /**
     * one more required key merges
     *
     * @param list<array{id: string}> $a
     * @param list<array{id: string, b: int}> $b
     */
    public function pair1(bool $c, array $a, array $b): int
    {
        $rows = $c ? $a : $b;
        dumpType($rows);

        return count($rows);
    }

    /**
     * one more required key and an optional one merge
     *
     * @param list<array{id: string}> $a
     * @param list<array{id: string, b: int, c?: int}> $b
     */
    public function pair2(bool $c, array $a, array $b): int
    {
        $rows = $c ? $a : $b;
        dumpType($rows);

        return count($rows);
    }

    /**
     * one unrelated value merges
     *
     * @param list<array{t: 'a', x: int}> $a
     * @param list<array{t: 'b', x: int}> $b
     */
    public function pair3(bool $c, array $a, array $b): int
    {
        $rows = $c ? $a : $b;
        dumpType($rows);

        return count($rows);
    }

    /**
     * two unrelated values stay apart
     *
     * @param list<array{t: 'a', x: int}> $a
     * @param list<array{t: 'b', x: string}> $b
     */
    public function pair4(bool $c, array $a, array $b): int
    {
        $rows = $c ? $a : $b;
        dumpType($rows);

        return count($rows);
    }

    /**
     * an unrelated value and a missing key stay apart
     *
     * @param list<array{t: 'a', x: int}> $a
     * @param list<array{t: 'b'}> $b
     */
    public function pair5(bool $c, array $a, array $b): int
    {
        $rows = $c ? $a : $b;
        dumpType($rows);

        return count($rows);
    }

    /**
     * one key merges only into a single type
     *
     * @param list<array{a: true}|array{b: int}> $a
     * @param list<array{a: false}|array{b: string}> $b
     */
    public function pair6(bool $c, array $a, array $b): int
    {
        $rows = $c ? $a : $b;
        dumpType($rows);

        return count($rows);
    }

    /**
     * optional keys do not cover each other
     *
     * @param list<array{a?: int, id: string}> $a
     * @param list<array{b?: int, id: string}> $b
     */
    public function pair7(bool $c, array $a, array $b): int
    {
        $rows = $c ? $a : $b;
        dumpType($rows);

        return count($rows);
    }

    /**
     * only the covered shape merges
     *
     * @param list<array{id: string, a: int}> $a
     * @param list<array{id: string, a: int, b: int}|array{id: string, c: int}> $b
     */
    public function pair8(bool $c, array $a, array $b): int
    {
        $rows = $c ? $a : $b;
        dumpType($rows);

        return count($rows);
    }

    /**
     * the later shape finds its pair
     *
     * @param list<array{id: string, a: int}|array{id: string, b: int}> $a
     * @param list<array{id: string, b: string}> $b
     */
    public function pair9(bool $c, array $a, array $b): int
    {
        $rows = $c ? $a : $b;
        dumpType($rows);

        return count($rows);
    }

    /**
     * lists of one more element merge
     *
     * @param list<array{int}> $a
     * @param list<array{int, int}> $b
     */
    public function pair10(bool $c, array $a, array $b): int
    {
        $rows = $c ? $a : $b;
        dumpType($rows);

        return count($rows);
    }

    /**
     * lists of two more elements stay apart
     *
     * @param list<array{int}> $a
     * @param list<array{int, int, int}> $b
     */
    public function pair11(bool $c, array $a, array $b): int
    {
        $rows = $c ? $a : $b;
        dumpType($rows);

        return count($rows);
    }

    /**
     * lists with two unrelated elements stay apart
     *
     * @param list<array{int, string}> $a
     * @param list<array{string, int}> $b
     */
    public function pair12(bool $c, array $a, array $b): int
    {
        $rows = $c ? $a : $b;
        dumpType($rows);

        return count($rows);
    }

    /**
     * nested shapes stay apart
     *
     * @param list<array{id: string, n: array{a: int, x: int}}> $a
     * @param list<array{id: string, n: array{b: int, x: int}}> $b
     */
    public function pair13(bool $c, array $a, array $b): int
    {
        $rows = $c ? $a : $b;
        dumpType($rows);

        return count($rows);
    }

    /**
     * an array of unknown keys absorbs the shapes
     *
     * @param list<array{id: string, a: int}|array{id: string, b: int}> $a
     * @param list<array<string, int>> $b
     */
    public function pair14(bool $c, array $a, array $b): int
    {
        $rows = $c ? $a : $b;
        dumpType($rows);

        return count($rows);
    }

    /**
     * an empty array stays beside the shapes
     *
     * @param list<array{id: string, a: int}|array{id: string, b: int}> $a
     * @param list<array{}> $b
     */
    public function pair15(bool $c, array $a, array $b): int
    {
        $rows = $c ? $a : $b;
        dumpType($rows);

        return count($rows);
    }

    /**
     * keys 0 and 1 written out are a list's
     *
     * @param array{0: int, 1: int} $a
     * @param array{int, string} $b
     */
    public function listKeys(bool $c, array $a, array $b): int
    {
        $row = $c ? $a : $b;
        dumpType($row);

        return count($row);
    }

    /**
     * keys 0 and 1 that are both optional are not a list's, unless the shape is written as a list
     *
     * @param array{0?: int, 1?: int} $a
     * @param array{0?: string, 1?: int} $b
     * @param list{0?: int, 1?: int} $c
     * @param list{0?: string, 1?: int} $d
     */
    public function optionalListKeys(bool $x, array $a, array $b, array $c, array $d): void
    {
        $row = $x ? $a : $b;
        dumpType($row);
        dumpType(array_is_list($row));
        $list = $x ? $c : $d;
        dumpType($list);
    }

    /**
     * a list and a shape with one more key merge
     *
     * @param array{int} $a
     * @param array{0: int, a: int} $b
     */
    public function listAndShape(bool $c, array $a, array $b): bool
    {
        $row = $c ? $a : $b;
        dumpType($row);

        return array_is_list($row);
    }

    /**
     * keys 1 and 0 are not a list's
     *
     * @param array{0: int, 1?: int} $a
     * @param array{1: int, 0: int} $b
     */
    public function reversedKeys(bool $c, array $a, array $b): bool
    {
        $row = $c ? $a : $b;

        return array_is_list($row);
    }

    /** @param list<int> $xs */
    public function loop(array $xs): int
    {
        $rows = [];
        foreach ($xs as $x) {
            if ($x > 1) {
                $rows[] = ['id' => $x, 'a' => 'a', 'b' => 'b'];
            } elseif ($x > 0) {
                $rows[] = ['id' => $x, 'c' => 'c'];
            } else {
                $rows[] = ['id' => $x, 'c' => 'c', 'd' => 'd'];
            }
        }
        dumpType($rows);

        return count($rows);
    }

    /**
     * a loop joins the shapes of its passes into one with optional keys
     *
     * @param list<string> $flags
     */
    public function loopState(array $flags): string
    {
        $options = ['mode' => 'a'];
        foreach ($flags as $flag) {
            if ($flag === 'v') {
                $options['verbose'] = true;
                $options['level'] = 3;
            } elseif ($flag === 'q') {
                $options['quiet'] = true;
                $options['level'] = 0;
                $options['why'] = $flag;
            }
        }
        dumpType($options);

        return isset($options['quiet']) ? $options['why'] : $options['mode'];
    }

    /** the same writes in branches keep their shapes */
    public function branchState(string $flag): string
    {
        $options = ['mode' => 'a'];
        if ($flag === 'v') {
            $options['verbose'] = true;
            $options['level'] = 3;
        } elseif ($flag === 'q') {
            $options['quiet'] = true;
            $options['level'] = 0;
            $options['why'] = $flag;
        }
        dumpType($options);

        return isset($options['quiet']) ? $options['why'] : $options['mode'];
    }

    /** @param array{id: int, a: int}|null $row */
    public function coalesce(?array $row): int
    {
        $row = $row ?? ['id' => 1, 'b' => 2];
        dumpType($row);

        return $row['id'];
    }
}

/**
 * @phpstan-type A array{id: string, k0: int, j0: int}|array{id: string, k1: int, j1: int}|array{id: string, k2: int, j2: int}|array{id: string, k3: int, j3: int}|array{id: string, k4: int, j4: int}|array{id: string, k5: int, j5: int}|array{id: string, k6: int, j6: int}|array{id: string, k7: int, j7: int}|array{id: string, k8: int, j8: int}|array{id: string, k9: int, j9: int}|array{id: string, k10: int, j10: int}|array{id: string, k11: int, j11: int}|array{id: string, k12: int, j12: int}|array{id: string, k13: int, j13: int}|array{id: string, k14: int, j14: int}|array{id: string, k15: int, j15: int}|array{id: string, k16: int, j16: int}|array{id: string, k17: int, j17: int}|array{id: string, k18: int, j18: int}|array{id: string, k19: int, j19: int}|array{id: string, k20: int, j20: int}|array{id: string, k21: int, j21: int}|array{id: string, k22: int, j22: int}|array{id: string, k23: int, j23: int}|array{id: string, k24: int, j24: int}|array{id: string, k25: int, j25: int}|array{id: string, k26: int, j26: int}|array{id: string, k27: int, j27: int}|array{id: string, k28: int, j28: int}|array{id: string, k29: int, j29: int}|array{id: string, k30: int, j30: int}|array{id: string, k31: int, j31: int}|array{id: string, k32: int, j32: int}|array{id: string, k33: int, j33: int}|array{id: string, k34: int, j34: int}|array{id: string, k35: int, j35: int}|array{id: string, k36: int, j36: int}|array{id: string, k37: int, j37: int}|array{id: string, k38: int, j38: int}|array{id: string, k39: int, j39: int}|array{id: string, k40: int, j40: int}|array{id: string, k41: int, j41: int}
 * @phpstan-type B array{id: string, k42: int, j42: int}|array{id: string, k43: int, j43: int}|array{id: string, k44: int, j44: int}|array{id: string, k45: int, j45: int}|array{id: string, k46: int, j46: int}|array{id: string, k47: int, j47: int}|array{id: string, k48: int, j48: int}|array{id: string, k49: int, j49: int}|array{id: string, k50: int, j50: int}|array{id: string, k51: int, j51: int}|array{id: string, k52: int, j52: int}|array{id: string, k53: int, j53: int}|array{id: string, k54: int, j54: int}|array{id: string, k55: int, j55: int}|array{id: string, k56: int, j56: int}|array{id: string, k57: int, j57: int}|array{id: string, k58: int, j58: int}|array{id: string, k59: int, j59: int}|array{id: string, k60: int, j60: int}|array{id: string, k61: int, j61: int}|array{id: string, k62: int, j62: int}|array{id: string, k63: int, j63: int}|array{id: string, k64: int, j64: int}|array{id: string, k65: int, j65: int}|array{id: string, k66: int, j66: int}|array{id: string, k67: int, j67: int}|array{id: string, k68: int, j68: int}|array{id: string, k69: int, j69: int}|array{id: string, k70: int, j70: int}|array{id: string, k71: int, j71: int}|array{id: string, k72: int, j72: int}|array{id: string, k73: int, j73: int}|array{id: string, k74: int, j74: int}|array{id: string, k75: int, j75: int}|array{id: string, k76: int, j76: int}|array{id: string, k77: int, j77: int}|array{id: string, k78: int, j78: int}|array{id: string, k79: int, j79: int}|array{id: string, k80: int, j80: int}|array{id: string, k81: int, j81: int}|array{id: string, k82: int, j82: int}|array{id: string, k83: int, j83: int}|array{id: string, k84: int, j84: int}
 */
final class Limit85
{
    /**
     * @param list<A> $a
     * @param list<B> $b
     * @return list<A|B>
     */
    public function pick(bool $c, array $a, array $b): array
    {
        $rows = $c ? $a : $b;
        dumpType($rows);

        return $rows;
    }
}

/**
 * @phpstan-type A array{id: string, k0: int, j0: int}|array{id: string, k1: int, j1: int}|array{id: string, k2: int, j2: int}|array{id: string, k3: int, j3: int}|array{id: string, k4: int, j4: int}|array{id: string, k5: int, j5: int}|array{id: string, k6: int, j6: int}|array{id: string, k7: int, j7: int}|array{id: string, k8: int, j8: int}|array{id: string, k9: int, j9: int}|array{id: string, k10: int, j10: int}|array{id: string, k11: int, j11: int}|array{id: string, k12: int, j12: int}|array{id: string, k13: int, j13: int}|array{id: string, k14: int, j14: int}|array{id: string, k15: int, j15: int}|array{id: string, k16: int, j16: int}|array{id: string, k17: int, j17: int}|array{id: string, k18: int, j18: int}|array{id: string, k19: int, j19: int}|array{id: string, k20: int, j20: int}|array{id: string, k21: int, j21: int}|array{id: string, k22: int, j22: int}|array{id: string, k23: int, j23: int}|array{id: string, k24: int, j24: int}|array{id: string, k25: int, j25: int}|array{id: string, k26: int, j26: int}|array{id: string, k27: int, j27: int}|array{id: string, k28: int, j28: int}|array{id: string, k29: int, j29: int}|array{id: string, k30: int, j30: int}|array{id: string, k31: int, j31: int}|array{id: string, k32: int, j32: int}|array{id: string, k33: int, j33: int}|array{id: string, k34: int, j34: int}|array{id: string, k35: int, j35: int}|array{id: string, k36: int, j36: int}|array{id: string, k37: int, j37: int}|array{id: string, k38: int, j38: int}|array{id: string, k39: int, j39: int}|array{id: string, k40: int, j40: int}|array{id: string, k41: int, j41: int}|array{id: string, k42: int, j42: int}
 * @phpstan-type B array{id: string, k43: int, j43: int}|array{id: string, k44: int, j44: int}|array{id: string, k45: int, j45: int}|array{id: string, k46: int, j46: int}|array{id: string, k47: int, j47: int}|array{id: string, k48: int, j48: int}|array{id: string, k49: int, j49: int}|array{id: string, k50: int, j50: int}|array{id: string, k51: int, j51: int}|array{id: string, k52: int, j52: int}|array{id: string, k53: int, j53: int}|array{id: string, k54: int, j54: int}|array{id: string, k55: int, j55: int}|array{id: string, k56: int, j56: int}|array{id: string, k57: int, j57: int}|array{id: string, k58: int, j58: int}|array{id: string, k59: int, j59: int}|array{id: string, k60: int, j60: int}|array{id: string, k61: int, j61: int}|array{id: string, k62: int, j62: int}|array{id: string, k63: int, j63: int}|array{id: string, k64: int, j64: int}|array{id: string, k65: int, j65: int}|array{id: string, k66: int, j66: int}|array{id: string, k67: int, j67: int}|array{id: string, k68: int, j68: int}|array{id: string, k69: int, j69: int}|array{id: string, k70: int, j70: int}|array{id: string, k71: int, j71: int}|array{id: string, k72: int, j72: int}|array{id: string, k73: int, j73: int}|array{id: string, k74: int, j74: int}|array{id: string, k75: int, j75: int}|array{id: string, k76: int, j76: int}|array{id: string, k77: int, j77: int}|array{id: string, k78: int, j78: int}|array{id: string, k79: int, j79: int}|array{id: string, k80: int, j80: int}|array{id: string, k81: int, j81: int}|array{id: string, k82: int, j82: int}|array{id: string, k83: int, j83: int}|array{id: string, k84: int, j84: int}|array{id: string, k85: int, j85: int}
 */
final class Limit86
{
    /**
     * @param list<A> $a
     * @param list<B> $b
     */
    public function pick(bool $c, array $a, array $b): int
    {
        $rows = $c ? $a : $b;
        foreach ($rows as $row) {
            dumpType($row['id']);
            $this->show($row['id']);
            foreach ($row as $key => $value) {
                dumpType($key);
                $this->show($value);
            }
        }

        return count($rows);
    }

    private function show(string $value): void
    {
        echo $value;
    }
}

/**
 * more than 256 values in lists of several lengths make one list
 *
 * @phpstan-type A array{'a'}|array{'a', 'b', 'c'}|array{'a', 'b', 'c', 'd', 'e'}|array{'a', 'b', 'c', 'd', 'e', 'f', 'g'}|array{'a', 'b', 'c', 'd', 'e', 'f', 'g', 'h', 'i'}|array{'a', 'b', 'c', 'd', 'e', 'f', 'g', 'h', 'i', 'j', 'k'}|array{'a', 'b', 'c', 'd', 'e', 'f', 'g', 'h', 'i', 'j', 'k', 'l', 'm'}|array{'a', 'b', 'c', 'd', 'e', 'f', 'g', 'h', 'i', 'j', 'k', 'l', 'm', 'n', 'o'}|array{'a', 'b', 'c', 'd', 'e', 'f', 'g', 'h', 'i', 'j', 'k', 'l', 'm', 'n', 'o', 'p', 'q'}|array{'a', 'b', 'c', 'd', 'e', 'f', 'g', 'h', 'i', 'j', 'k', 'l', 'm', 'n', 'o', 'p', 'q', 'r', 's'}|array{'a', 'b', 'c', 'd', 'e', 'f', 'g', 'h', 'i', 'j', 'k', 'l', 'm', 'n', 'o', 'p', 'q', 'r', 's', 't', 'u'}|array{'a', 'b', 'c', 'd', 'e', 'f', 'g', 'h', 'i', 'j', 'k', 'l', 'm', 'n', 'o', 'p', 'q', 'r', 's', 't', 'u', 'v', 'w'}
 * @phpstan-type B array{'A', 'B'}|array{'A', 'B', 'C', 'D'}|array{'A', 'B', 'C', 'D', 'E', 'F'}|array{'A', 'B', 'C', 'D', 'E', 'F', 'G', 'H'}|array{'A', 'B', 'C', 'D', 'E', 'F', 'G', 'H', 'I', 'J'}|array{'A', 'B', 'C', 'D', 'E', 'F', 'G', 'H', 'I', 'J', 'K', 'L'}|array{'A', 'B', 'C', 'D', 'E', 'F', 'G', 'H', 'I', 'J', 'K', 'L', 'M', 'N'}|array{'A', 'B', 'C', 'D', 'E', 'F', 'G', 'H', 'I', 'J', 'K', 'L', 'M', 'N', 'O', 'P'}|array{'A', 'B', 'C', 'D', 'E', 'F', 'G', 'H', 'I', 'J', 'K', 'L', 'M', 'N', 'O', 'P', 'Q', 'R'}|array{'A', 'B', 'C', 'D', 'E', 'F', 'G', 'H', 'I', 'J', 'K', 'L', 'M', 'N', 'O', 'P', 'Q', 'R', 'S', 'T'}|array{'A', 'B', 'C', 'D', 'E', 'F', 'G', 'H', 'I', 'J', 'K', 'L', 'M', 'N', 'O', 'P', 'Q', 'R', 'S', 'T', 'U', 'V'}
 */
final class ListLengths
{
    /**
     * @param A $a
     * @param B $b
     */
    public function pick(bool $c, array $a, array $b): int
    {
        $row = $c ? $a : $b;
        dumpType($row);

        return count($row);
    }
}

/**
 * more than 256 values in lists of one length make a list of the values
 *
 * @phpstan-type A array{int, array{a0: int, a1: int, a2: int, a3: int, a4: int, a5: int, a6: int, a7: int, a8: int, a9: int, a10: int, a11: int, a12: int, a13: int, a14: int, a15: int, a16: int, a17: int, a18: int, a19: int, a20: int, a21: int, a22: int, a23: int, a24: int, a25: int, a26: int, a27: int, a28: int, a29: int, a30: int, a31: int, a32: int, a33: int, a34: int, a35: int, a36: int, a37: int, a38: int, a39: int, a40: int, a41: int, a42: int, a43: int, a44: int, a45: int, a46: int, a47: int, a48: int, a49: int, a50: int, a51: int, a52: int, a53: int, a54: int, a55: int, a56: int, a57: int, a58: int, a59: int, a60: int, a61: int, a62: int, a63: int, a64: int, a65: int, a66: int, a67: int, a68: int, a69: int, a70: int, a71: int, a72: int, a73: int, a74: int, a75: int, a76: int, a77: int, a78: int, a79: int, a80: int, a81: int, a82: int, a83: int, a84: int, a85: int, a86: int, a87: int, a88: int, a89: int, a90: int, a91: int, a92: int, a93: int, a94: int, a95: int, a96: int, a97: int, a98: int, a99: int, a100: int, a101: int, a102: int, a103: int, a104: int, a105: int, a106: int, a107: int, a108: int, a109: int, a110: int, a111: int, a112: int, a113: int, a114: int, a115: int, a116: int, a117: int, a118: int, a119: int, a120: int, a121: int, a122: int, a123: int, a124: int, a125: int, a126: int, a127: int, a128: int, a129: int}, array{b0: int, b1: int, b2: int, b3: int, b4: int, b5: int, b6: int, b7: int, b8: int, b9: int, b10: int, b11: int, b12: int, b13: int, b14: int, b15: int, b16: int, b17: int, b18: int, b19: int, b20: int, b21: int, b22: int, b23: int, b24: int, b25: int, b26: int, b27: int, b28: int, b29: int, b30: int, b31: int, b32: int, b33: int, b34: int, b35: int, b36: int, b37: int, b38: int, b39: int, b40: int, b41: int, b42: int, b43: int, b44: int, b45: int, b46: int, b47: int, b48: int, b49: int, b50: int, b51: int, b52: int, b53: int, b54: int, b55: int, b56: int, b57: int, b58: int, b59: int, b60: int, b61: int, b62: int, b63: int, b64: int, b65: int, b66: int, b67: int, b68: int, b69: int, b70: int, b71: int, b72: int, b73: int, b74: int, b75: int, b76: int, b77: int, b78: int, b79: int, b80: int, b81: int, b82: int, b83: int, b84: int, b85: int, b86: int, b87: int, b88: int, b89: int, b90: int, b91: int, b92: int, b93: int, b94: int, b95: int, b96: int, b97: int, b98: int, b99: int, b100: int, b101: int, b102: int, b103: int, b104: int, b105: int, b106: int, b107: int, b108: int, b109: int, b110: int, b111: int, b112: int, b113: int, b114: int, b115: int, b116: int, b117: int, b118: int, b119: int, b120: int, b121: int, b122: int, b123: int, b124: int, b125: int, b126: int, b127: int, b128: int, b129: int}}
 * @phpstan-type B array{string, array{a0: int, a1: int, a2: int, a3: int, a4: int, a5: int, a6: int, a7: int, a8: int, a9: int, a10: int, a11: int, a12: int, a13: int, a14: int, a15: int, a16: int, a17: int, a18: int, a19: int, a20: int, a21: int, a22: int, a23: int, a24: int, a25: int, a26: int, a27: int, a28: int, a29: int, a30: int, a31: int, a32: int, a33: int, a34: int, a35: int, a36: int, a37: int, a38: int, a39: int, a40: int, a41: int, a42: int, a43: int, a44: int, a45: int, a46: int, a47: int, a48: int, a49: int, a50: int, a51: int, a52: int, a53: int, a54: int, a55: int, a56: int, a57: int, a58: int, a59: int, a60: int, a61: int, a62: int, a63: int, a64: int, a65: int, a66: int, a67: int, a68: int, a69: int, a70: int, a71: int, a72: int, a73: int, a74: int, a75: int, a76: int, a77: int, a78: int, a79: int, a80: int, a81: int, a82: int, a83: int, a84: int, a85: int, a86: int, a87: int, a88: int, a89: int, a90: int, a91: int, a92: int, a93: int, a94: int, a95: int, a96: int, a97: int, a98: int, a99: int, a100: int, a101: int, a102: int, a103: int, a104: int, a105: int, a106: int, a107: int, a108: int, a109: int, a110: int, a111: int, a112: int, a113: int, a114: int, a115: int, a116: int, a117: int, a118: int, a119: int, a120: int, a121: int, a122: int, a123: int, a124: int, a125: int, a126: int, a127: int, a128: int, a129: int}, array{b0: int, b1: int, b2: int, b3: int, b4: int, b5: int, b6: int, b7: int, b8: int, b9: int, b10: int, b11: int, b12: int, b13: int, b14: int, b15: int, b16: int, b17: int, b18: int, b19: int, b20: int, b21: int, b22: int, b23: int, b24: int, b25: int, b26: int, b27: int, b28: int, b29: int, b30: int, b31: int, b32: int, b33: int, b34: int, b35: int, b36: int, b37: int, b38: int, b39: int, b40: int, b41: int, b42: int, b43: int, b44: int, b45: int, b46: int, b47: int, b48: int, b49: int, b50: int, b51: int, b52: int, b53: int, b54: int, b55: int, b56: int, b57: int, b58: int, b59: int, b60: int, b61: int, b62: int, b63: int, b64: int, b65: int, b66: int, b67: int, b68: int, b69: int, b70: int, b71: int, b72: int, b73: int, b74: int, b75: int, b76: int, b77: int, b78: int, b79: int, b80: int, b81: int, b82: int, b83: int, b84: int, b85: int, b86: int, b87: int, b88: int, b89: int, b90: int, b91: int, b92: int, b93: int, b94: int, b95: int, b96: int, b97: int, b98: int, b99: int, b100: int, b101: int, b102: int, b103: int, b104: int, b105: int, b106: int, b107: int, b108: int, b109: int, b110: int, b111: int, b112: int, b113: int, b114: int, b115: int, b116: int, b117: int, b118: int, b119: int, b120: int, b121: int, b122: int, b123: int, b124: int, b125: int, b126: int, b127: int, b128: int, b129: int}}
 */
final class OversizedList
{
    /**
     * @param A $a
     * @param B $b
     */
    public function pick(bool $c, array $a, array $b): int
    {
        $row = $c ? $a : $b;
        foreach ($row as $index => $value) {
            dumpType($index);
        }

        return count($row);
    }
}
