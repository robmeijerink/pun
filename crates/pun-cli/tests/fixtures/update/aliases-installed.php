<?php return array(
    'root' => array(
        'name' => 'acme/app',
        'pretty_version' => 'dev-main',
        'version' => 'dev-main',
        'reference' => null,
        'type' => 'library',
        'install_path' => __DIR__ . '/../../',
        'aliases' => array(
            0 => '3.x-dev',
        ),
        'dev' => true,
    ),
    'versions' => array(
        'a/branch' => array(
            'pretty_version' => 'dev-main',
            'version' => 'dev-main',
            'reference' => null,
            'type' => 'metapackage',
            'install_path' => null,
            'aliases' => array(
                0 => '2.0.10',
                1 => '2.x-dev',
            ),
            'dev_requirement' => false,
        ),
        'a/default' => array(
            'pretty_version' => 'dev-main',
            'version' => 'dev-main',
            'reference' => null,
            'type' => 'metapackage',
            'install_path' => null,
            'aliases' => array(
                0 => '9999999-dev',
            ),
            'dev_requirement' => false,
        ),
        'a/dev' => array(
            'pretty_version' => 'dev-main',
            'version' => 'dev-main',
            'reference' => null,
            'type' => 'metapackage',
            'install_path' => null,
            'aliases' => array(
                0 => '9.0',
            ),
            'dev_requirement' => true,
        ),
        'a/plain' => array(
            'pretty_version' => '1.0.0',
            'version' => '1.0.0.0',
            'reference' => null,
            'type' => 'metapackage',
            'install_path' => null,
            'aliases' => array(
                0 => '1.5.0',
            ),
            'dev_requirement' => false,
        ),
        'a/same' => array(
            'pretty_version' => 'dev-main',
            'version' => 'dev-main',
            'reference' => null,
            'type' => 'metapackage',
            'install_path' => null,
            'aliases' => array(
                0 => '5.x-dev',
            ),
            'dev_requirement' => false,
        ),
        'a/unaliased' => array(
            'pretty_version' => 'dev-main',
            'version' => 'dev-main',
            'reference' => null,
            'type' => 'metapackage',
            'install_path' => null,
            'aliases' => array(
                0 => '4.x-dev',
            ),
            'dev_requirement' => false,
        ),
        'acme/app' => array(
            'pretty_version' => 'dev-main',
            'version' => 'dev-main',
            'reference' => null,
            'type' => 'library',
            'install_path' => __DIR__ . '/../../',
            'aliases' => array(
                0 => '3.x-dev',
            ),
            'dev_requirement' => false,
        ),
        'acme/rooted' => array(
            'dev_requirement' => false,
            'replaced' => array(
                0 => '3.x-dev',
                1 => 'dev-main',
            ),
        ),
        'p/self' => array(
            'dev_requirement' => false,
            'provided' => array(
                0 => '2.0.10',
                1 => '2.x-dev',
                2 => 'dev-main',
            ),
        ),
        'r/def' => array(
            'dev_requirement' => false,
            'replaced' => array(
                0 => '9999999-dev',
                1 => 'dev-main',
            ),
        ),
        'r/dev' => array(
            'dev_requirement' => true,
            'replaced' => array(
                0 => '9.0',
                1 => 'dev-main',
            ),
        ),
        'r/fixed' => array(
            'dev_requirement' => false,
            'replaced' => array(
                0 => '1.0',
            ),
        ),
        'r/plain' => array(
            'dev_requirement' => false,
            'replaced' => array(
                0 => '1.0.0',
                1 => '1.5.0',
            ),
        ),
        'r/same' => array(
            'dev_requirement' => false,
            'replaced' => array(
                0 => '5.x-dev',
                1 => 'dev-main',
            ),
        ),
        'r/self' => array(
            'dev_requirement' => false,
            'replaced' => array(
                0 => '2.0.10',
                1 => '2.x-dev',
                2 => 'dev-main',
            ),
        ),
        'r/un' => array(
            'dev_requirement' => false,
            'replaced' => array(
                0 => '4.x-dev',
                1 => 'dev-main',
            ),
        ),
    ),
);
