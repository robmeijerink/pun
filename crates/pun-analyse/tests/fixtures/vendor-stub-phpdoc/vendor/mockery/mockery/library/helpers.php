<?php

if (! \function_exists('array_is_list')) {
    /**
     * @param array<mixed> $array
     */
    function array_is_list(array $array): bool
    {
        $i = -1;
        foreach ($array as $k => $v) {
            if ($k !== ++$i) {
                return false;
            }
        }

        return true;
    }
}

if (! \function_exists('str_starts_with')) {
    function str_starts_with(string $haystack, string $needle): bool
    {
        return \strncmp($haystack, $needle, \strlen($needle)) === 0;
    }
}

if (! \function_exists('str_contains')) {
    function str_contains(string $haystack, string $needle): bool
    {
        return '' === $needle || \strpos($haystack, $needle) !== false;
    }
}
