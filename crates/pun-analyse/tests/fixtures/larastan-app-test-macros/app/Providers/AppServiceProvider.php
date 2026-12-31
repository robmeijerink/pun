<?php

namespace App\Providers;

use App\Store;
use Illuminate\Support\ServiceProvider;

class AppServiceProvider extends ServiceProvider
{
    public function boot(): void
    {
        Store::macro('fromProvider', fn (): int => 1);
    }
}
