<?php

namespace App;

use Vendor\Post;
use Vendor\Record;

final class Example
{
    public function run(Record $record): void
    {
        assert($record instanceof Post);

        $changed = $record->status !== 'draft';

        if ($changed) {
            echo 'changed';
        }
    }
}
