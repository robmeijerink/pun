<?php

namespace SimpleXmlElementProperty;

use function PHPStan\Testing\assertType;

function f(\SimpleXMLElement $xml): void
{
	assertType('(SimpleXMLElement|null)', $xml->a);
	assertType('(SimpleXMLElement|null)', $xml->a->b);
	assertType('SimpleXMLElement|null', $xml['attr']);
	assertType('bool', $xml->a == 1);
}

/**
 * @property string $title
 */
class Doc extends \SimpleXMLElement
{
	public int $declared = 1;
}

function g(Doc $doc): void
{
	assertType('(SimpleXmlElementProperty\\Doc|null)', $doc->title);
	assertType('int', $doc->declared);
	assertType('(SimpleXmlElementProperty\\Doc|null)', $doc->other);
	assertType('(SimpleXmlElementProperty\\Doc|null)', $doc->other->deeper);
	assertType('bool', isset($doc->other));
}
