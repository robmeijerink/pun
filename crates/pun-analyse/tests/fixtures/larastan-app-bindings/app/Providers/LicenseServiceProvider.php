<?php

namespace App\Providers;

use App\License\LicenseServiceInterface;
use Illuminate\Support\ServiceProvider;

class LicenseServiceProvider extends ServiceProvider
{
    public function register(): void
    {
        app()->scoped('License', static fn (): LicenseServiceInterface => app(LicenseServiceInterface::class));
    }
}
