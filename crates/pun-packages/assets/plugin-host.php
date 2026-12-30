<?php

// pun's Composer plugin host: runs a project's Composer plugins on Composer's own classes.
//
// argv: the pinned composer.phar; `init` or `late`; then the names of the plugins pun runs itself (kept out of here).
// PUN_PLUGIN_HOST_OPTIONS holds JSON: "scripts", false under --no-scripts, and "installer", the options of the
// install or update the command runs (null for a command without one, such as run-script).
// The host builds a real Composer object from the project in the working directory, as `composer install` would, so
// Composer's PluginManager activates the allowed plugins installed in vendor/ and Composer dispatches `init`. With
// `late`, the plugins were installed by this command, after Composer would have started: Composer activates such a
// plugin as it installs it and never sends it `init`, so the host loads them only after `init`.
//
// In an install, Composer's `Installer` runs the events, and plugins look for it in the backtrace: Symfony Flex keeps
// it, then clones it to run an install of its own. So the host makes one with the command's options, and activates
// the late plugins, syncs and dispatches inside a closure bound to it.
//
// pun then sends one JSON request per line on stdin, and the host answers each on stdout after the token in
// PUN_PLUGIN_HOST_TOKEN, at the end of a line, so the plugins' own output passes through untouched:
//
//   {"op": "dispatch", "event": "post-autoload-dump", "args": [], "dev": true, "phase": "before"}
//       Runs the event's plugin listeners: "before" those at priority 0 and up, which Composer runs before the
//       project's scripts, "after" the negative ones. pun runs the scripts between the two. The answer says whether
//       the event has any listener ("listened") and whether one stopped its propagation ("stopped"): pun then runs
//       neither its scripts nor the "after" phase.
//   {"op": "operations", "dev": true}
//       Dispatches `pre-operations-exec` with the operations from vendor/composer/installed.json to composer.lock, as
//       Composer does once the lock is written and before it changes vendor/.
//   {"op": "sync"}
//       Reads vendor/composer/installed.json again and activates the plugins installed or updated since, as
//       Composer's PluginInstaller does while it installs them.
//
// Before each request the host reads composer.json and composer.lock again when pun changed them, as Composer's
// commands make a new Composer object after they edit them.
//
// The answer is {}, the dispatch's fields, or {"error": "..."}.

Phar::loadPhar($argv[1], 'composer.phar');
require 'phar://composer.phar/src/bootstrap.php';

use Composer\DependencyResolver\LocalRepoTransaction;
use Composer\EventDispatcher\EventDispatcher;
use Composer\Factory;
use Composer\Filter\PlatformRequirementFilter\PlatformRequirementFilterFactory;
use Composer\Installer;
use Composer\Installer\InstallerEvents;
use Composer\IO\ConsoleIO;
use Composer\IO\IOInterface;
use Composer\Json\JsonFile;
use Composer\Package\Loader\RootPackageLoader;
use Composer\Package\Locker;
use Composer\Package\RootPackage;
use Composer\Plugin\PluginManager;
use Composer\Script\Event as ScriptEvent;
use Composer\Util\Platform;
use Symfony\Component\Console\Helper\HelperSet;
use Symfony\Component\Console\Helper\QuestionHelper;
use Symfony\Component\Console\Input\ArrayInput;

final class PunPluginManager extends PluginManager
{
    /** @var list<string> */
    public static $skipped = [];

    /** @var bool */
    public static $late = false;

    public function loadInstalledPlugins(): void
    {
        if (!self::$late) {
            parent::loadInstalledPlugins();
        }
    }

    public function loadLate(): void
    {
        self::$late = false;
        parent::loadInstalledPlugins();
    }

    public function isPluginAllowed(string $package, bool $isGlobalPlugin, bool $optional = false, bool $prompt = true): bool
    {
        if (!$isGlobalPlugin && in_array($package, self::$skipped, true)) {
            return false;
        }

        return parent::isPluginAllowed($package, $isGlobalPlugin, $optional, $prompt);
    }
}

final class PunFactory extends Factory
{
    protected function createPluginManager(IOInterface $io, \Composer\Composer $composer, ?\Composer\PartialComposer $globalComposer = null, $disablePlugins = false): PluginManager
    {
        return new PunPluginManager($io, $composer, $globalComposer, $disablePlugins);
    }
}

PunPluginManager::$late = $argv[2] === 'late';
PunPluginManager::$skipped = array_slice($argv, 3);
$token = (string) getenv('PUN_PLUGIN_HOST_TOKEN');
$options = json_decode((string) getenv('PUN_PLUGIN_HOST_OPTIONS'), true) ?: [];

function answer(string $token, array $reply): void
{
    fwrite(STDOUT, $token.json_encode((object) $reply)."\n");
    fflush(STDOUT);
}

/** The installer Composer's install, update or create-project command would set up with `$o`. */
function installer(IOInterface $io, \Composer\Composer $composer, array $o): Installer
{
    $config = $composer->getConfig();
    // `BaseCommand::getPreferredInstallOptions`.
    $preferred = $config->get('preferred-install');
    $source = $preferred === 'source';
    $dist = $preferred === 'dist';
    if ($o['prefer-source'] || $o['prefer-dist']) {
        [$source, $dist] = [$o['prefer-source'], $o['prefer-dist']];
    }
    $ignore = $o['ignore-platform-reqs'] ?: ($o['ignore-platform-req'] ?: false);
    $prefix = $o['apcu-autoloader-prefix'];

    return Installer::create($io, $composer)
        ->setPreferSource($source)
        ->setPreferDist($dist)
        ->setPlatformRequirementFilter(PlatformRequirementFilterFactory::fromBoolOrList($ignore))
        ->setDumpAutoloader(!$o['no-autoloader'])
        ->setOptimizeAutoloader($o['optimize-autoloader'] || $config->get('optimize-autoloader'))
        ->setClassMapAuthoritative($o['classmap-authoritative'] || $config->get('classmap-authoritative'))
        ->setApcuAutoloader($o['apcu-autoloader'] || $prefix !== null || $config->get('apcu-autoloader'), $prefix);
}

$input = new ArrayInput([]);
$input->setInteractive(false);
// The question helper Composer's Application has: a plugin's question gets its default answer, as under -n.
$io = new ConsoleIO($input, Factory::createOutput(), new HelperSet([new QuestionHelper()]));
\Composer\Util\ErrorHandler::register($io);

/** composer.json and the lock as the host's Composer object last read them. */
function files(\Composer\Composer $composer): array
{
    $file = Factory::getComposerFile();
    $lock = $composer->getConfig()->get('lock') ? Factory::getLockFile($file) : Platform::getDevNull();

    return [$file, (string) @file_get_contents($file), $lock, (string) @file_get_contents($lock)];
}

try {
    // pun runs the project's scripts itself, so the host's own dispatches run only the plugins' listeners. The
    // dispatcher still says whether scripts run: an install a plugin starts on its own, as Flex does, reads it.
    $composer = (new PunFactory())->createComposer($io, getcwd().'/'.Factory::getComposerFile(), false, getcwd(), true, true);
    $composer->getEventDispatcher()->setRunScripts($options['scripts'] ?? true);
    $installer = isset($options['installer']) ? installer($io, $composer, $options['installer']) : null;
    // Runs `$f` inside the installer, which is then in the backtrace, with the root's scripts out of the events.
    $inside = $installer === null ? null : \Closure::bind(function (callable $f) {
        return $f();
    }, $installer, Installer::class);
    $run = function (callable $f) use ($inside, $composer) {
        $package = $composer->getPackage();
        $scripts = $package->getScripts();
        $package->setScripts([]);
        try {
            return $inside === null ? $f() : $inside($f);
        } finally {
            $package->setScripts($scripts);
        }
    };
    $seen = files($composer);
    $run(function () use ($composer) {
        $composer->getPluginManager()->loadLate();
    });
} catch (\Throwable $e) {
    answer($token, ['error' => $e->getMessage()]);
    exit(1);
}
answer($token, []);

$dispatcher = $composer->getEventDispatcher();
// Takes the listeners of the other phase out of the event, and gives them back.
$split = \Closure::bind(function (string $name, bool $before): array {
    $out = [];
    foreach ($this->listeners[$name] ?? [] as $priority => $listeners) {
        if (($priority >= 0) !== $before) {
            $out[$priority] = $listeners;
            unset($this->listeners[$name][$priority]);
        }
    }

    return $out;
}, $dispatcher, EventDispatcher::class);
$join = \Closure::bind(function (string $name, array $out): void {
    foreach ($out as $priority => $listeners) {
        $this->listeners[$name][$priority] = array_merge($this->listeners[$name][$priority] ?? [], $listeners);
    }
}, $dispatcher, EventDispatcher::class);
$listened = \Closure::bind(function (string $name): bool {
    foreach ($this->listeners[$name] ?? [] as $listeners) {
        if ($listeners !== []) {
            return true;
        }
    }

    return false;
}, $dispatcher, EventDispatcher::class);

$repo = $composer->getRepositoryManager()->getLocalRepository();
$pm = $composer->getPluginManager();

while (($line = fgets(STDIN)) !== false) {
    $request = json_decode($line, true);
    try {
        $now = files($composer);
        if ($now !== $seen) {
            [$file, $json, $lock] = $now;
            if ($json !== $seen[1]) {
                $loader = new RootPackageLoader($composer->getRepositoryManager(), $composer->getConfig(), null, null, $io);
                $composer->setPackage($loader->load(JsonFile::parseJson($json, $file), RootPackage::class, getcwd()));
            }
            $locker = new Locker($io, new JsonFile($lock, null, $io), $composer->getInstallationManager(), $json, $composer->getLoop()->getProcessExecutor());
            $locker->setRepositoryManager($composer->getRepositoryManager());
            $composer->setLocker($locker);
            $seen = $now;
        }
        $reply = [];
        $dev = $request['dev'] ?? true;
        if ($installer !== null && isset($request['dev'])) {
            $installer->setDevMode($dev);
        }
        if ($request['op'] === 'dispatch') {
            $name = $request['event'];
            Platform::putEnv('COMPOSER_DEV_MODE', $dev ? '1' : '0');
            // Composer's installer is an update's from its first event.
            if ($installer !== null && ($name === 'pre-update-cmd' || $name === 'post-update-cmd')) {
                $installer->setUpdate(true);
            }
            $reply['listened'] = $listened($name);
            $out = $split($name, $request['phase'] === 'before');
            $event = new ScriptEvent($name, $composer, $io, $dev, $request['args'] ?? []);
            try {
                $run(function () use ($dispatcher, $name, $event) {
                    $dispatcher->dispatch($name, $event);
                });
            } finally {
                $join($name, $out);
            }
            $reply['stopped'] = $event->isPropagationStopped();
        } elseif ($request['op'] === 'operations') {
            $locker = $composer->getLocker();
            if ($locker->isLocked()) {
                $transaction = new LocalRepoTransaction($locker->getLockedRepository($dev), $repo);
                $run(function () use ($dispatcher, $dev, $transaction) {
                    $dispatcher->dispatchInstallerEvent(InstallerEvents::PRE_OPERATIONS_EXEC, $dev, true, $transaction);
                });
            }
        } elseif ($request['op'] === 'sync') {
            $run(function () use ($repo, $pm) {
                $before = [];
                foreach ($repo->getPackages() as $package) {
                    $before[$package->getName()] = $package;
                }
                $repo->reload();
                foreach ($repo->getPackages() as $package) {
                    if ($package->getType() !== 'composer-plugin' && $package->getType() !== 'composer-installer') {
                        continue;
                    }
                    $old = $before[$package->getName()] ?? null;
                    if ($old !== null && $old->getVersion() === $package->getVersion() && $old->getDistReference() === $package->getDistReference()) {
                        continue;
                    }
                    if ($old !== null) {
                        $pm->deactivatePackage($old);
                    }
                    $pm->registerPackage($package, true);
                }
            });
        }
        answer($token, $reply);
    } catch (\Throwable $e) {
        answer($token, ['error' => $e->getMessage()]);
    }
}
