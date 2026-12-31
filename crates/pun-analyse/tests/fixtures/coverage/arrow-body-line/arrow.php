<?php declare(strict_types = 1);

namespace ArrowBodyLine;

function wrapped(string $json): void
{
	echo 1;
	$read = fn (): string => (
		json_decode($json)
	);
	$nested = fn (): string => ((
		json_decode($json)
	));
	$plain = fn (): string =>
		json_decode($json);
	echo $read() . $nested() . $plain();
}
