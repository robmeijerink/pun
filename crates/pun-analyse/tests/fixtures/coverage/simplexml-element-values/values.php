<?php

namespace SimpleXmlElementValues;

use function PHPStan\Testing\assertType;

function offsets(\SimpleXMLElement $xml): void
{
	assertType('(SimpleXMLElement|null)', $xml->a[0]);
	assertType('(SimpleXMLElement|null)', $xml->a[0]->b);
	assertType('string', (string) $xml->a[0]->b[1]->c['id']);
	$xml->a[0]->addChild('x');
	$xml->f->g[1]->h = 'z';
	$xml[0]->addChild('x');
}

function comparisons(\SimpleXMLElement $xml, ?\stdClass $other): void
{
	var_dump($xml->a > 3, $xml->a->b == 1, 1.5 <= $xml->a, $xml > 3);
	var_dump($xml->a == [], $other > 3);
}

function arithmetic(\SimpleXMLElement $xml): void
{
	assertType('float|int', $xml + 1);
	assertType('(float|int)', $xml->a + 1);
	assertType('(float|int)', $xml->a - $xml->b);
	assertType('(float|int)', 2 * $xml->a);
	assertType('(float|int)', -$xml->a);
	var_dump($xml->a ** 2, $xml ** 2);
	$total = 0.5;
	$total += $xml->a;
	assertType('float', $total);
}
