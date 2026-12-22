<?php

namespace ReceiverTemplates;

interface Handler
{
    /** @throws \Throwable */
    public function report(\Throwable $e): void;
}

trait Reports
{
    public function handler(): Handler
    {
        return new class implements Handler
        {
            /** @throws \Exception */
            public function report(\Throwable $e): void
            {
            }
        };
    }
}
