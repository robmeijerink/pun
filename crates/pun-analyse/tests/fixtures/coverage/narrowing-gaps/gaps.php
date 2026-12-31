<?php declare(strict_types = 1);

namespace NarrowingGaps;

use function PHPStan\dumpType;

class Command
{
	public function argument(string $name): ?string
	{
		return null;
	}

	public static function option(): int|string|null
	{
		return null;
	}

	// a `match` arm narrows the remembered call in the arms after it
	public function handle(): void
	{
		echo 1;
		echo match ($this->argument('version')) {
			'patch' => 'patch',
			null => 'none',
			default => dumpType($this->argument('version')),
		};
		dumpType($this->argument('version'));
		echo match (self::option()) {
			null => 'none',
			default => dumpType(self::option()),
		};
	}
}

// a strict in_array() of false or null in a list of variables
function search(string|false $a, ?string $b, int|false|null $c): void
{
	echo 1;
	if (in_array(false, [$a, $c], true)) {
		dumpType($a);
		return;
	}
	dumpType($a);
	dumpType($c);
	if (!in_array(null, [$b, $c], true)) {
		dumpType($b);
		dumpType($c);
	} else {
		dumpType($b);
	}
}

// FilterVarDynamicReturnTypeExtension
function filtered(mixed $value, string $text, int $number, ?string $maybe): void
{
	echo 1;
	dumpType(filter_var($value));
	dumpType(filter_var($value, FILTER_DEFAULT));
	dumpType(filter_var($value, FILTER_SANITIZE_NUMBER_INT));
	dumpType(filter_var($text, FILTER_SANITIZE_NUMBER_INT));
	dumpType(filter_var($number, FILTER_SANITIZE_EMAIL));
	dumpType(filter_var($maybe, FILTER_SANITIZE_URL));
	dumpType(filter_var($value, FILTER_SANITIZE_FULL_SPECIAL_CHARS));
	dumpType(filter_var($value, FILTER_VALIDATE_INT));
	dumpType(filter_var($value, FILTER_VALIDATE_INT, FILTER_NULL_ON_FAILURE));
	dumpType(filter_var($value, FILTER_VALIDATE_BOOL));
	dumpType(filter_var($value, FILTER_VALIDATE_FLOAT));
	dumpType(filter_var($value, FILTER_VALIDATE_EMAIL));
	dumpType(filter_var($value, FILTER_VALIDATE_URL));
	dumpType(filter_var($value, FILTER_VALIDATE_DOMAIN));
	dumpType(filter_var($text, FILTER_VALIDATE_EMAIL));
	dumpType(filter_var($maybe, FILTER_VALIDATE_URL));
	dumpType(filter_var($number, FILTER_VALIDATE_IP));
}

/** @param array<string>|string|null $header */
function header($header): void
{
	echo 1;
	dumpType(filter_var($header, FILTER_VALIDATE_EMAIL));
	dumpType(filter_var($header, FILTER_VALIDATE_EMAIL) ?: 'x@reverse.proxy');
}
