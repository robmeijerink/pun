<?php

namespace App;

final class Image
{
    public static function channels(string $data): int
    {
        $info = getimagesizefromstring($data);

        return $info === false ? 0 : $info['channels'] ?? 3;
    }

    public static function hasChannels(string $file): bool
    {
        $info = getimagesize($file);

        return $info !== false && isset($info['channels']);
    }

    public static function unchecked(string $file): int
    {
        $info = getimagesize($file);

        return $info === false ? 0 : $info['channels'];
    }

    public static function bits(string $file): int
    {
        $info = getimagesize($file);

        return $info === false ? 0 : $info['bits'] ?? 8;
    }

    public static function mime(string $file): string
    {
        $info = getimagesizefromstring($file);

        return $info === false ? '' : $info['mime'] ?? 'x';
    }

    public static function width(string $file): bool
    {
        $info = getimagesize($file);

        return $info !== false && isset($info[0]);
    }

    public static function height(string $file): int
    {
        $info = getimagesize($file);

        return $info === false ? 0 : $info[1];
    }
}
