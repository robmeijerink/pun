<?php

declare(strict_types=1);

namespace DomXpathQueryHeaders;

use DOMNode;
use DOMXPath;

use function PHPStan\dumpType;

function sumNodes(DOMXPath $xpath, string $query): float
{
    $nodes = $xpath->query($query);
    dumpType($nodes);
    if ($nodes === false) {
        return 0.0;
    }
    $total = 0.0;
    foreach ($nodes as $node) {
        dumpType($node);
        if (! $node instanceof DOMNode) {
            continue;
        }
        $total += (float) $node->nodeValue;
    }

    return $total;
}

function headers(): int
{
    $headers = getallheaders();
    dumpType($headers);
    dumpType(apache_request_headers());

    return count($headers);
}
