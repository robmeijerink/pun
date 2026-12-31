<?php

namespace App\Console\Commands\Pun;

use Illuminate\Console\Command;

class SetAliasesOverriddenCommand extends Command
{
    protected $signature = 'pun:set-aliases-overridden';

    protected $aliases = ['pun:from-property'];

    protected function configure(): void
    {
        $this->setAliases(['pun:from-configure']);
    }

    public function handle(): void
    {
        $this->argument('nope');
    }
}
