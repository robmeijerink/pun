<?php

declare(strict_types=1);

function runCommand(string $command): string
{
    $descriptorSpec = [
        0 => ['pipe', 'r'],
        1 => ['pipe', 'w'],
        2 => ['pipe', 'w'],
    ];

    $process = proc_open($command, $descriptorSpec, $pipes);
    \PHPStan\dumpType($pipes);

    if (!is_resource($process)) {
        return '';
    }

    fclose($pipes[0]);
    $output = (string) stream_get_contents($pipes[1]);
    fclose($pipes[1]);
    fclose($pipes[2]);
    proc_close($process);

    return $output;
}

/** @param array<int, list<string>> $spec */
function runWith(string $command, array $spec): void
{
    proc_open($command, $spec, $pipes);
    \PHPStan\dumpType($pipes);
    proc_open($command, [1 => ['pipe', 'w']], $one);
    \PHPStan\dumpType($one);
    echo $one['x'];
}

function publicKeyOf(OpenSSLAsymmetricKey $key): string
{
    $details = openssl_pkey_get_details($key);
    \PHPStan\dumpType($details);
    echo $details['bits'];

    if ($details === false || $details['type'] !== OPENSSL_KEYTYPE_RSA || $details['bits'] < 2048) {
        throw new RuntimeException('Unsupported key.');
    }

    return $details['key'];
}

function requestFor(OpenSSLAsymmetricKey $key): OpenSSLCertificateSigningRequest
{
    $request = openssl_csr_new(['commonName' => 'Example'], $key);
    \PHPStan\dumpType($request);
    assert($request !== false && $request !== true);

    return $request;
}
