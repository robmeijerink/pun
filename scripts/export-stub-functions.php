<?php

declare(strict_types=1);

/*
 * The built-in functions PHPStan 2.3.5 reflects from the phpstorm-stubs in its phar (a PhpFunctionReflection whose
 * file is in phpstan.phar) instead of its signature map (a NativeFunctionReflection): Swoole's `defer()`, APCu's
 * functions. Rector's RemoveExtraParametersRector skips them (shouldSkipFunctionReflection()). From the phar's own
 * container with its default config, as Rector's.
 *
 *   php scripts/export-stub-functions.php   writes crates/pun-lint/data/stub-functions.txt
 *
 * One lowercase name a line, of the functions in crates/pun-phpstan/data/symbols.json.
 *
 * It also writes crates/pun-analyse/data/stub-phpdoc-functions.txt: the global functions PHPStan's stub files declare
 * (StubFilesProvider with the default config). BetterReflectionProvider::getCustomFunction() gives a package's
 * function of one of these names the stub's PHPDoc, so Mockery's array_is_list() polyfill still narrows to a list.
 */

use PHPStan\DependencyInjection\ContainerFactory;
use PHPStan\PhpDoc\StubFilesProvider;
use PHPStan\Reflection\Php\PhpFunctionReflection;
use PHPStan\Reflection\ReflectionProvider;

$root = dirname(__DIR__);
Phar::loadPhar($root.'/.oracle/phpstan/vendor/phpstan/phpstan/phpstan.phar', 'phpstan.phar');

require 'phar://phpstan.phar/vendor/autoload.php';

$tmp = sys_get_temp_dir().'/pun-stub-functions-'.bin2hex(random_bytes(8));
if (! @mkdir($tmp, 0700)) {
    fwrite(STDERR, "could not create $tmp\n");
    exit(1);
}
register_shutdown_function(fn () => exec('rm -rf '.escapeshellarg($tmp)));

$container = (new ContainerFactory($tmp))->create($tmp, [], []);
$provider = $container->getByType(ReflectionProvider::class);
$symbols = json_decode(file_get_contents($root.'/crates/pun-phpstan/data/symbols.json'), true, flags: JSON_THROW_ON_ERROR);
$stubs = [];
foreach (array_keys($symbols['functions']) as $name) {
    $function = $provider->getFunction(new PhpParser\Node\Name($name), null);
    if ($function instanceof PhpFunctionReflection && str_contains((string) $function->getFileName(), 'phpstan.phar')) {
        $stubs[] = strtolower($name);
    }
}
sort($stubs);
file_put_contents($root.'/crates/pun-lint/data/stub-functions.txt', implode('', array_map(fn ($n) => $n."\n", $stubs)));

$phpDocs = [];
foreach ($container->getByType(StubFilesProvider::class)->getStubFiles() as $file) {
    preg_match_all('/^function\s+&?\s*(\w+)\s*\(/m', file_get_contents($file), $matches);
    array_push($phpDocs, ...array_map(strtolower(...), $matches[1]));
}
$phpDocs = array_unique($phpDocs);
sort($phpDocs);
file_put_contents($root.'/crates/pun-analyse/data/stub-phpdoc-functions.txt', implode('', array_map(fn ($n) => $n."\n", $phpDocs)));
