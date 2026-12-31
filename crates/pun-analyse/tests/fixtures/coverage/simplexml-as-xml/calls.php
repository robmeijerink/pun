<?php

declare(strict_types=1);

namespace SimpleXmlAsXml;

final class Document extends \SimpleXMLElement
{
}

/** @return string|false */
function give(\SimpleXMLElement $xml): string|false
{
	return $xml->asXML();
}

function types(\SimpleXMLElement $xml, Document $document, string $file, ?string $maybe): void
{
	\PHPStan\dumpType($xml->asXML());
	\PHPStan\dumpType($xml->asXML($file));
	\PHPStan\dumpType($xml->asXML(null));
	\PHPStan\dumpType($xml->asXML($maybe));
	\PHPStan\dumpType($xml->asXML(filename: $file));
	\PHPStan\dumpType($xml->saveXML());
	\PHPStan\dumpType($xml->saveXML($file));
	\PHPStan\dumpType($document->asXML());
	\PHPStan\dumpType($document->saveXML($file));
}
