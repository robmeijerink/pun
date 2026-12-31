<?php

namespace App\Console\Commands\Pun;

use Illuminate\Console\Command;

class SetAliasesCommand extends Command
{
    protected $signature = 'pun:set-aliases {--F|force}';

    protected function configure(): void
    {
        parent::configure();

        $this->setAliases(['pun:set-aliases-again']);
    }

    public function handle(): void
    {
        $this->argument('nope');
        $this->option('force');
    }
}
