<?php

namespace App\Providers;

use App\License\Clock;
use App\License\LicenseService;
use App\License\LicenseServiceInterface;
use Illuminate\Support\ServiceProvider;

class AppServiceProvider extends ServiceProvider
{
    public function register(): void
    {
        $this->app->bind(LicenseServiceInterface::class, LicenseService::class);
        $this->app->singleton('clock', fn ($app) => $app->make(Clock::class));
        // bindings that name each other end the chain
        $this->app->bind('ping', fn () => resolve('pong'));
        $this->app->bind('pong', fn () => resolve('ping'));
    }
}
