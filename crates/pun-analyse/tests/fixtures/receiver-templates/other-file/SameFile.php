<?php

namespace ReceiverTemplates;

interface SameHandler
{
    /** @throws \Throwable */
    public function report(\Throwable $e): void;
}

trait SameReports
{
    public function handler(): SameHandler
    {
        return new class implements SameHandler
        {
            /** @throws \Exception */
            public function report(\Throwable $e): void
            {
            }
        };
    }
}

class SameReporter
{
    use SameReports;
}
