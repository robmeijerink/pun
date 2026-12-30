<?php

namespace Acme\Recorder;

use Composer\Composer;
use Composer\EventDispatcher\Event;
use Composer\EventDispatcher\EventSubscriberInterface;
use Composer\Installer;
use Composer\Installer\InstallerEvent;
use Composer\IO\IOInterface;
use Composer\Plugin\PluginInterface;
use Composer\Script\Event as ScriptEvent;

final class Plugin implements PluginInterface, EventSubscriberInterface
{
    public function activate(Composer $composer, IOInterface $io): void
    {
        self::log('activate '.$composer->getPackage()->getName());
    }

    public function deactivate(Composer $composer, IOInterface $io): void {}

    public function uninstall(Composer $composer, IOInterface $io): void {}

    public static function getSubscribedEvents(): array
    {
        return [
            'init' => 'mid',
            'pre-install-cmd' => 'mid',
            'pre-update-cmd' => 'mid',
            'pre-operations-exec' => 'operations',
            'pre-autoload-dump' => 'mid',
            'post-autoload-dump' => [['early', 10], ['mid', 0], ['late', -10]],
            'post-install-cmd' => 'mid',
            'post-update-cmd' => 'mid',
            // Events only scripts dispatch, by `@recorded` and `@halt`.
            'recorded' => 'mid',
            'halt' => 'halt',
        ];
    }

    public function early(Event $e): void { self::log($e->getName().' plugin 10 '.getenv('COMPOSER_DEV_MODE')); }
    public function mid(Event $e): void
    {
        $args = $e instanceof ScriptEvent && $e->getArguments() ? ' ('.implode(', ', $e->getArguments()).')' : '';
        self::log($e->getName().' plugin 0 '.getenv('COMPOSER_DEV_MODE').$args);
        $fail = @file_get_contents(getcwd().'/fail');
        if ($fail === $e->getName().' throw') {
            throw new \RuntimeException('the recorder failed');
        }
        if ($fail === $e->getName().' echo') {
            echo "the recorder says hello\n";
        }
        if ($fail === $e->getName().' exit') {
            exit(3);
        }
    }
    public function late(Event $e): void { self::log($e->getName().' plugin -10 '.getenv('COMPOSER_DEV_MODE')); }

    /** Stops the event: its scripts and the listeners after this one don't run. */
    public function halt(Event $e): void
    {
        self::log($e->getName().' plugin 0, stopped');
        $e->stopPropagation();
    }

    public function operations(InstallerEvent $e): void
    {
        $operations = array_map(static function ($o) { return strip_tags($o->show(false)); }, $e->getTransaction()->getOperations());
        self::log($e->getName().' plugin 0 '.($e->isDevMode() ? 'dev' : 'no-dev').': '.implode(', ', $operations));
    }

    /** Writes `line` to events.log, marked when Composer's Installer is running it, as it is in an install. */
    private static function log(string $line): void
    {
        foreach (debug_backtrace() as $frame) {
            if (($frame['object'] ?? null) instanceof Installer) {
                $line .= ' (installer)';
                break;
            }
        }
        file_put_contents(getcwd().'/events.log', $line."\n", FILE_APPEND);
    }
}
