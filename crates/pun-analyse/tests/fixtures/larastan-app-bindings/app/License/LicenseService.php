<?php

namespace App\License;

class LicenseService implements LicenseServiceInterface
{
    public function status(): LicenseStatus
    {
        return new LicenseStatus();
    }
}
