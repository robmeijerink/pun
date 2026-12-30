<?php

namespace App\License;

interface LicenseServiceInterface
{
    public function status(): LicenseStatus;
}
