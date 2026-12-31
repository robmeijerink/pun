<?php

namespace App;

$ready = true;
$f = function () use (&$ready) {
    if ($ready) {
        echo 'reference';
    }
};
$g = function () use ($ready) {
    if ($ready) {
        echo 'value';
    }
};

function siblings(): void
{
    $ready = true;
    $before = function () use ($ready) {
        if ($ready) {
            echo 'before';
        }
    };
    $f = function () use (&$ready) {
        if ($ready) {
            echo 'reference';
        }
    };
    $after = function () use ($ready) {
        if ($ready) {
            echo 'after';
        }
    };
}

function outer(): void
{
    $ready = true;
    if ($ready) {
        echo 'before';
    }
    $f = function () use (&$ready) {
        $ready = false;
    };
    if ($ready) {
        echo 'after';
    }
}

function leftOfAnd(bool $other): void
{
    $ready = true;
    $f = function (bool $other) use (&$ready) {
        if ($ready && $other) {
            echo 'left';
        }
    };
}

function rightOfAnd(): void
{
    $ready = true;
    $f = function () use (&$ready) {
        $on = true;
        if ($on && $ready) {
            echo 'right';
        }
    };
}

function capturedNotTested(): void
{
    $ready = true;
    $f = function () use (&$ready) {
        $on = true;
        if ($on) {
            $ready = false;
        }
        if (1 === 1) {
            echo 'literal';
        }
    };
}

function noReference(): void
{
    $ready = true;
    if ($ready) {
        echo 'plain';
    }
}

function assignedReference(): void
{
    $ready = true;
    $alias = &$ready;
    if ($ready) {
        echo 'assigned';
    }
}

function foreachReference(): void
{
    $all = [1];
    $on = true;
    foreach ($all as &$value) {
        if ($on) {
            echo 'foreach';
        }
    }
}

function referenceParameter(bool &$ready): void
{
    $ready = true;
    if ($ready) {
        echo 'parameter';
    }
}

function otherFunction(): void
{
    $ready = true;
    if ($ready) {
        echo 'other';
    }
}

function compoundReferenceAssign(): void
{
    $on = true;
    $b = true;
    if ($on && ($a = &$b)) {
        echo 'compound';
    }
}

function andWithoutReference(bool $other): void
{
    $on = true;
    if ($on && $other) {
        echo 'and';
    }
}
-----
<?php

namespace App;

$ready = true;
$f = function () use (&$ready) {
    if ($ready) {
        echo 'reference';
    }
};
$g = function () use ($ready) {
    echo 'value';
};

function siblings(): void
{
    $ready = true;
    $before = function () use ($ready) {
        echo 'before';
    };
    $f = function () use (&$ready) {
        if ($ready) {
            echo 'reference';
        }
    };
    $after = function () use ($ready) {
        if ($ready) {
            echo 'after';
        }
    };
}

function outer(): void
{
    $ready = true;
    echo 'before';
    $f = function () use (&$ready) {
        $ready = false;
    };
    if ($ready) {
        echo 'after';
    }
}

function leftOfAnd(bool $other): void
{
    $ready = true;
    $f = function (bool $other) use (&$ready) {
        if ($ready && $other) {
            echo 'left';
        }
    };
}

function rightOfAnd(): void
{
    $ready = true;
    $f = function () use (&$ready) {
        $on = true;
        if ($on && $ready) {
            echo 'right';
        }
    };
}

function capturedNotTested(): void
{
    $ready = true;
    $f = function () use (&$ready) {
        $on = true;
        $ready = false;
        echo 'literal';
    };
}

function noReference(): void
{
    $ready = true;
    echo 'plain';
}

function assignedReference(): void
{
    $ready = true;
    $alias = &$ready;
    echo 'assigned';
}

function foreachReference(): void
{
    $all = [1];
    $on = true;
    foreach ($all as &$value) {
        echo 'foreach';
    }
}

function referenceParameter(bool &$ready): void
{
    $ready = true;
    if ($ready) {
        echo 'parameter';
    }
}

function otherFunction(): void
{
    $ready = true;
    echo 'other';
}

function compoundReferenceAssign(): void
{
    $on = true;
    $b = true;
    if ($on && ($a = &$b)) {
        echo 'compound';
    }
}

function andWithoutReference(bool $other): void
{
    $on = true;
    if ($other) {
        echo 'and';
    }
}
