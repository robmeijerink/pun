<?php

declare(strict_types=1);

/*
 * What PHP and Composer's json-schema library answer for the URL and email checks of `composer validate`, for the ports
 * in crates/pun-packages/src/php.rs and src/validate/schema.rs. Writes crates/pun-packages/tests/fixtures/php-filters.json:
 * - email: {input: valid}, filter_var(FILTER_VALIDATE_EMAIL), as ValidatingArrayLoader checks;
 * - email_unicode: {input: valid}, the same with FILTER_FLAG_EMAIL_UNICODE, as the schema's "email" format checks;
 * - url: {input: {scheme, host, user, pass} | false}, parse_url's scheme, host and user info, or false when it fails;
 * - validate_url: {input: valid}, filter_var(FILTER_VALIDATE_URL), as `composer browse` checks a URL;
 * - uri: {input: valid}, json-schema's UriValidator (the "uri" format), from .oracle/composer/composer.phar.
 *
 *   php scripts/export-php-filters.php
 */

$emails = [
    'a@example.com', 'first.last@example.com', 'a+tag@example.co.uk', 'user@sub.example.com', 'x@localhost',
    'not-an-email', '@example.com', 'a@', 'a@@example.com', 'a b@example.com', '"a b"@example.com', '"a\\"b"@example.com',
    'a.@example.com', '.a@example.com', 'a..b@example.com', 'a@example', 'a@-example.com', 'a@example-.com',
    'a@exa_mple.com', 'a@[127.0.0.1]', 'a@[IPv6:::1]', 'a@[IPv6:2001:db8::1]', 'a@[256.0.0.1]', 'a@example.c',
    'a@1example.com', 'a@example.123', 'a@xn--bcher-kva.example', 'a@EXAMPLE.COM', "a@example.com\n", ' a@example.com',
    'a@example.com ', 'ünicode@example.com', 'a@ünicode.com', str_repeat('a', 64).'@example.com',
    str_repeat('a', 65).'@example.com', 'a@'.str_repeat('b', 63).'.com', 'a@'.str_repeat('b', 64).'.com',
    'a@'.implode('.', array_fill(0, 60, 'abcd')).'.com', "a!#$%&'*+/=?^_`{|}~-@example.com", 'a(b)@example.com',
    'a@example.com.', 'a@.example.com', '', 'a@b.c.d.e.f.gh',
];

require 'phar://'.dirname(__DIR__).'/.oracle/composer/composer.phar/vendor/autoload.php';

$urls = [
    'https://example.com', 'http://example.com/path?q=1#f', 'HTTPS://EXAMPLE.COM', 'ftp://example.com', 'example.com',
    '//example.com', 'http://', 'http:///path', 'http:/example.com', 'http:example.com', 'https://user:pass@example.com:8080/x',
    'https://example.com:99999', 'https://example.com:0', 'https://example.com:abc', 'https://[::1]:8080/', 'https://[::1',
    'irc://irc.libera.chat/composer', 'ircs://irc.libera.chat:6697/x', 'mailto:a@example.com', 'https://ex ample.com',
    'https://example.com:', 'https://@example.com', 'h-t.tp+s://example.com', '1http://example.com', 'http//example.com',
    'localhost:8080', 'https://exa mple.com/path', "https://example.com\n", 'https://example.com/a b', 'https://ünicode.com',
    'https://example.com?x', 'https://example.com#x', 'https:// example.com', 'https://example.com:80:80', 'javascript:alert(1)',
    'https:', ':https://example.com', 'https://a@b@c.com', 'https://example.com/../x', 'http://example.com:65535',
    'http://example.com:65536', 'https://exam%20ple.com',
];

$uris = array_merge($urls, [
    'https://example.com/a/b?c=d#e', 'https://example.com/a{b', 'https://example.com/a<b', 'https://exa..mple.com',
    'https://[2001:db8::1]/', 'https://example.com:0/', 'https://example.com:65535/', 'https://user@example.com/',
    'mailto:a@example.com', 'mailto:not-an-email', 'urn:isbn:0451450523', 'news:comp.lang.php', 'news:bad group',
    'tel:+1-201-555-0123', 'tel:abc', 'data:text/plain,hi', 'file:/etc/passwd', 'MAILTO:A@EXAMPLE.COM', 'ftp://x',
    'git+ssh://example.com/repo', 'https://example.com/%7Euser', "https://example.com/a\nb", 'https://', 'https:',
]);

// The URLs above, and what FILTER_VALIDATE_URL checks beyond parse_url: the characters it keeps, the host of an http
// or https URL (a hostname, its labels and their length, or an IPv6 address in brackets), the schemes that need no
// host, and the user info.
$validateUrls = array_merge($urls, [
    'https://example.com/', 'https://example.com.', 'https://a.b.c.d.example', 'https://ex-ample.com', 'https://-example.com',
    'https://example-.com', 'https://exa_mple.com', 'https://1example.com', 'https://123', 'https://example..com',
    'https://.example.com', 'https://a-', 'https://a.-b', 'https://a.b-', 'https://'.str_repeat('a', 63).'.com',
    'https://'.str_repeat('a', 64).'.com', 'https://'.implode('.', array_fill(0, 63, 'abc')).'.com',
    'https://'.implode('.', array_fill(0, 64, 'abc')), 'https://[::1]/', 'https://[2001:db8::1]:443/x', 'https://[::ffff:1.2.3.4]/',
    'https://[1:2:3:4:5:6:7:8]/', 'https://[1:2:3:4:5:6:7:8:9]/', 'https://[::g]/', 'https://[]/', 'https://[fe80::1%25eth0]/',
    'https://127.0.0.1/', 'https://256.0.0.1/', 'ftp://ex_ample.com', 'ftp://-x', 'git://github.com/acme/x.git',
    'ssh://git@github.com/acme/x', 'mailto:', 'news:comp.lang.php', 'file:///etc/passwd', 'file:/etc/passwd',
    'urn:isbn:0451450523', 'MAILTO:a@example.com', 'https://user@example.com', 'https://us%41er@example.com',
    'https://us%a1er@example.com', 'https://us%4ger@example.com', 'https://us%4@example.com', 'https://us"er@example.com',
    'https://us{er@example.com', 'https://:pass@example.com', 'https://user:p:ss@example.com', 'https://user:pa%20ss@example.com',
    'https://user:pa ss@example.com', 'https://example.com/a{b}', 'https://example.com/a|b', 'https://example.com/a\\b',
    'https://example.com/a^b~c', 'https://example.com/a`b', "https://example.com/\x7f", "https://example.com/\x01", 'https://example.com/<x>',
    'https://github.com/composer/composer', 'https://github.com/composer/composer/issues', 'http://getcomposer.org/',
    'https://gitlab.com/acme/x.git', 'git@github.com:acme/x.git', 'https://example.com:8080', 'HTTP://Example.COM/',
]);

$out = ['email' => [], 'email_unicode' => [], 'url' => [], 'validate_url' => [], 'uri' => []];
foreach ($emails as $email) {
    $out['email'][$email] = false !== filter_var($email, FILTER_VALIDATE_EMAIL);
    $out['email_unicode'][$email] = false !== filter_var($email, FILTER_VALIDATE_EMAIL, FILTER_FLAG_EMAIL_UNICODE);
}
foreach ($uris as $uri) {
    $out['uri'][$uri] = JsonSchema\Tool\Validator\UriValidator::isValid($uri);
}
foreach ($validateUrls as $url) {
    $bits = parse_url($url);
    $out['url'][$url] = false === $bits ? false : [
        'scheme' => $bits['scheme'] ?? null, 'host' => $bits['host'] ?? null,
        'user' => $bits['user'] ?? null, 'pass' => $bits['pass'] ?? null,
    ];
    $out['validate_url'][$url] = false !== filter_var($url, FILTER_VALIDATE_URL);
}
file_put_contents(
    dirname(__DIR__).'/crates/pun-packages/tests/fixtures/php-filters.json',
    json_encode($out, JSON_PRETTY_PRINT | JSON_UNESCAPED_SLASHES | JSON_UNESCAPED_UNICODE | JSON_THROW_ON_ERROR)."\n",
);
printf("PHP %s: %d emails, %d urls, %d uris\n", PHP_VERSION, count($emails), count($validateUrls), count($uris));
