#!/usr/bin/env python3
"""Write crates/pun-cli/tests/fixtures/composer_inspect.json, the manifest of crates/pun-cli/tests/composer_inspect.rs:
small projects with what Composer 2.11.2 reports for its read-only commands (`licenses`, `check-platform-reqs`,
`suggests`, `fund`, `show`, `outdated`, `depends`, `prohibits`).

Each project resolves against inline `package` repositories with packagist.org disabled, so nothing needs the network:
Composer writes the lock itself (`update --no-install`), and the script writes vendor/composer/installed.json from it,
as an install would (each package's directory holds only a composer.json). A case records the command line, `exit`, `stdout` and
`stderr`. Pun's output is its own: the test compares the data (`--format=json` parsed, or the rows of the text) and
the exit code, where Composer's exception (exit 1 and its "In <file> line <n>:" block) is Pun's run error (exit 2).

usage: scripts/export-composer-inspect-cases.py   (needs php 8.5 and Composer 2.11.2 on the PATH, or .oracle/composer)
"""
import json, os, shutil, subprocess, tempfile

ROOT = os.path.dirname(os.path.dirname(os.path.abspath(__file__)))
PHAR = os.path.join(ROOT, '.oracle/composer/composer.phar')
OUT = os.path.join(ROOT, 'crates/pun-cli/tests/fixtures/composer_inspect.json')
COMPOSER = ['php', PHAR] if os.path.exists(PHAR) else ['composer']

SHA = '0123456789abcdef0123456789abcdef01234567'


def dist(name, version):
    return {'type': 'zip', 'url': f'https://example.com/{name}/{version}.zip'}


def pkg(name, version, **fields):
    p = {'name': name, 'version': version, 'dist': dist(name, version)}
    for k, v in fields.items():
        p[k.replace('_', '-')] = v
    return p


# The packages the projects choose from: licenses of each shape, suggestions, funding, a replaced and a provided
# name, a platform requirement, a branch with an alias, and newer releases for `--latest`.
PACKAGES = [
    pkg('acme/lib', '1.2.0', license='MIT', description='The library', require={'php': '>=7.4', 'acme/util': '^1.0'},
        suggest={'ext-foo': 'For speed', 'acme/extra': 'For more', 'acme/old-util': 'Replaced by util'},
        funding=[{'type': 'github', 'url': 'https://github.com/acme'}, {'type': 'custom', 'url': 'https://acme.example/donate'}],
        support={'source': 'https://github.com/acme/lib/tree/1.2.0'}, homepage='https://acme.example'),
    pkg('acme/lib', '1.3.0', license='MIT', description='The library', require={'php': '>=7.4', 'acme/util': '^1.0'}),
    pkg('acme/lib', '2.0.0', license='MIT', description='The library', require={'php': '>=8.0', 'acme/util': '^1.0'}),
    pkg('acme/util', '1.0.0', license=['BSD-3-Clause', 'GPL-2.0-only'], description='Utilities',
        replace={'acme/old-util': 'self.version'}, provide={'psr/log-implementation': '1.0'},
        require={'ext-json': '*'}, funding=[{'type': 'github', 'url': 'https://github.com/acme'}]),
    pkg('acme/util', '1.0.1', license=['BSD-3-Clause', 'GPL-2.0-only'], description='Utilities',
        replace={'acme/old-util': 'self.version'}, provide={'psr/log-implementation': '1.0'}, require={'ext-json': '*'},
        suggest={'acme/transitive': 'From util\non two lines'}),
    pkg('acme/dev-tool', '2.0.0', description='A dev tool', require={'php': '>=7.0', 'acme/lib': '^1.0'},
        suggest={'acme/extra': 'For dev', 'ext-json': 'The platform has it'}, funding=[{'type': 'patreon', 'url': 'https://patreon.com/tool'}]),
    pkg('acme/dev-tool', '2.1.0', description='A dev tool', require={'php': '>=7.0', 'acme/lib': '^1.0'}),
    pkg('acme/old', '1.0.0', license='proprietary', abandoned='acme/lib', description='Old'),
    pkg('acme/branch', 'dev-main', license='MIT', description='A branch', extra={'branch-alias': {'dev-main': '1.x-dev'}},
        source={'type': 'git', 'url': 'https://github.com/acme/branch.git', 'reference': SHA},
        dist={'type': 'zip', 'url': 'https://example.com/branch.zip', 'reference': SHA}),
    pkg('acme/conflicting', '1.0.0', license='MIT', conflict={'acme/lib': '<1.3'}),
    pkg('acme/needs-ext', '1.0.0', license='MIT', require={'ext-pun-missing': '*', 'php': '<7.0'}),
    pkg('acme/extra', '1.0.0', license='MIT', time='2024-01-02 03:04:05'),
    # Needs a PHP no one runs: `--latest` can't take it, so the installed version is the latest.
    pkg('acme/extra', '2.0.0', license='MIT', require={'php': '<7.0'}),
    pkg('acme/extra', '3.0.0', license='MIT', require={'php': '<7.0', 'acme/lib': '^2.0'}),
    pkg('acme/extra', '4.0.0', license='MIT', require={'php': '<7.0', 'acme/util': '^2.0'}),
    # Default branches: fund takes a package's funding from its default branch when that has any.
    pkg('acme/lib', 'dev-main', default_branch=True, funding=[{'type': 'github', 'url': 'https://github.com/acme-remote'}]),
    pkg('acme/dev-tool', 'dev-main', default_branch=True),
]

REPOS = [{'packagist.org': False}, {'type': 'package', 'package': PACKAGES}]


def j(value):
    return json.dumps(value, indent=4) + '\n'


def manifest(require=None, require_dev=None, **fields):
    m = {'name': 'acme/app', 'description': 'An app', 'license': 'MIT', 'version': '1.0.0',
         'require': {'php': '>=7.4', 'acme/lib': '^1.0', 'acme/branch': 'dev-main', 'acme/old': '^1.0'}
         if require is None else require,
         'require-dev': {'acme/dev-tool': '^2.0'} if require_dev is None else require_dev,
         'repositories': REPOS, 'suggest': {'acme/root-suggestion': 'From the root'}}
    for k, v in fields.items():
        m[k.replace('_', '-')] = v
    return m


APP = {'composer.json': j(manifest())}
# Locked at the older releases, so `--latest` has something to report.
PINNED = {'composer.json': j(manifest(require={'php': '>=7.4', 'acme/lib': '1.2.0', 'acme/branch': 'dev-main',
                                               'acme/old': '^1.0', 'acme/extra': '1.0.0'},
                                      require_dev={'acme/dev-tool': '2.0.0'}))}
# A package needs an extension no PHP has and a PHP older than any: `config.platform` lets Composer lock it, and
# check-platform-reqs ignores `config.platform`. The root provides one extension, which a requirement then meets.
PLATFORM = {'composer.json': j(manifest(require={'acme/needs-ext': '^1.0', 'ext-json': '*', 'ext-pun-provided': '^1.0',
                                                 'composer-plugin-api': '^2.0'},
                                        require_dev={'acme/dev-tool': '^2.0', 'ext-pun-provided': '^2.0'},
                                        provide={'ext-pun-provided': '1.5.0'},
                                        config={'platform': {'php': '5.6', 'ext-pun-missing': '1.0'}}))}
PLATFORM_OK = {'composer.json': j(manifest(require={'acme/lib': '^1.0', 'ext-pun-provided': '^1.0'},
                                           provide={'ext-pun-provided': '1.5.0'}))}

# The cooldown: with a period of 36500 days, a release from 1920 is past it and one from 2001 on is in it, for the
# next century. Each package shows one of `findLatestPackage`'s cases: the earliest of the versions held back, a
# held-back major, the installed version itself in the cooldown, a branch, a package the policy's `ignore` leaves out,
# `published-time` over `time`, an update past the cooldown with a newer one held back, and a platform warning about
# the installed version. Composer locks them without the policy, which the project then gets.
OLD, NEW = '1920-01-01 00:00:00', '2024-01-01 00:00:00'
COOL_PACKAGES = [
    pkg('cool/a', '1.0.0', time=OLD), pkg('cool/a', '1.0.5', time='2001-01-01 00:00:00'), pkg('cool/a', '1.1.0', time=NEW),
    pkg('cool/b', '1.0.0', time=OLD), pkg('cool/b', '2.0.0', time=NEW),
    pkg('cool/c', '1.0.0', time=NEW),
    pkg('cool/d', 'dev-main', time=NEW),
    pkg('cool/e', '1.0.0', time=OLD), pkg('cool/e', '1.1.0', time=NEW),
    pkg('cool/f', '1.0.0', time=OLD), pkg('cool/f', '1.1.0', time=OLD, published_time='2024-06-01T00:00:00+00:00'),
    pkg('cool/g', '1.0.0', time=OLD), pkg('cool/g', '1.2.0', time=OLD), pkg('cool/g', '1.3.0', time=NEW),
    pkg('cool/h', '1.0.0', time=OLD, require={'php': '>=99'}), pkg('cool/h', '2.0.0', time=OLD, require={'php': '>=99'}),
]
COOL_REQUIRE = {'cool/a': '1.0.0', 'cool/b': '1.0.0', 'cool/c': '1.0.0', 'cool/d': 'dev-main', 'cool/e': '1.0.0',
                'cool/f': '1.0.0', 'cool/g': '1.0.0', 'cool/h': '1.0.0'}
COOL_REPOS = [{'packagist.org': False}, {'type': 'package', 'package': COOL_PACKAGES}]
COOL = {'composer.json': j(manifest(require=COOL_REQUIRE, require_dev={}, repositories=COOL_REPOS))}
COOL_POLICY = {'after_lock': {'composer.json': j(manifest(
    require=COOL_REQUIRE, require_dev={}, repositories=COOL_REPOS,
    config={'policy': {'cooldown': {'period': '36500 days', 'ignore': {'cool/e': 'trusted'}}}}))}}
COOL_NOT_BLOCKING = {'after_lock': {'composer.json': j(manifest(
    require=COOL_REQUIRE, require_dev={}, repositories=COOL_REPOS,
    config={'policy': {'cooldown': {'period': '36500 days', 'block': False}}}))}}

# (name, files, argv after the global options, options)
# Packages that provide or replace a platform name: `getPackage` finds them for that name (`whatProvides` in a pool of
# every package), the installed one first.
PROVIDER = {'composer.json': j(manifest(require={'prov/ext': '1.0.0'}, require_dev={}, repositories=[{'packagist.org': False}, {'type': 'package', 'package': [
    pkg('prov/ext', '1.0.0', description='Provides it', provide={'ext-pun-nope': '1.2.0'}, replace={'lib-pun-gone': '2.0.0'}),
    pkg('prov/ext', '2.0.0', description='Provides it newer', provide={'ext-pun-nope': '3.0.0'}),
    pkg('prov/other', '1.5.0', description='Provides it too', provide={'ext-pun-nope': '1.0.0'})]}]))}
# The default branch installed: its `9999999-dev` alias stands for it among the installed packages too.
DEFAULT_BRANCH = {'composer.json': j(manifest(require={'acme/lib': 'dev-main'}, require_dev={}, minimum_stability='dev'))}
# A branch whose alias has the version another release of the package has: `getPackage` takes the alias.
TIE = {'composer.json': j(manifest(require={}, require_dev={}, repositories=[{'packagist.org': False}, {'type': 'package', 'package': [
    pkg('acme/tie', '1.0.x-dev', description='The release'),
    pkg('acme/tie', 'dev-feature', description='The branch', extra={'branch-alias': {'dev-feature': '1.0.x-dev'}})]}]))}
# Installed for another PHP (locked with --ignore-platform-reqs): the installed version needs a PHP no one runs. With
# no target, `findLatestPackage` looks at every version and takes an older one that meets the platform; when none
# does, the installed one stays the latest.
OFF_PLATFORM = {'composer.json': j(manifest(require={'off/lib': '^1.0', 'off/none': '^1.0'}, require_dev={}, repositories=[{'packagist.org': False}, {'type': 'package', 'package': [
    pkg('off/lib', '1.0.0', description='Runs here'),
    pkg('off/lib', '1.1.0', description='Needs a newer PHP', require={'php': '>=99'}),
    pkg('off/none', '0.9.0', require={'ext-pun-missing': '*'}),
    pkg('off/none', '1.0.0', require={'ext-pun-missing': '*'})]}]))}
BROKEN_INSTALLED = {'vendor/composer/installed.json': '{"packages": [\n'}

CASES = [
    # licenses
    ('licenses-json', APP, ['licenses', '--format=json'], {}),
    ('licenses-json-no-dev', APP, ['licenses', '--format=json', '--no-dev'], {}),
    ('licenses-json-locked', APP, ['licenses', '--format=json', '--locked'], {'installed': False}),
    ('licenses-json-locked-no-dev', APP, ['licenses', '--format=json', '--locked', '--no-dev'], {}),
    ('licenses-json-missing-dir', APP, ['licenses', '--format=json'], {'missing_dir': 'acme/util'}),
    ('licenses-json-no-vendor', APP, ['licenses', '--format=json'], {'installed': False}),
    ('licenses-summary', APP, ['licenses', '--format=summary'], {}),
    ('licenses-text', APP, ['licenses'], {}),
    ('licenses-bad-format', APP, ['licenses', '--format=xml'], {}),
    ('licenses-locked-no-lock', APP, ['licenses', '--locked'], {'lock': False}),
    ('licenses-no-composer-json', {}, ['licenses'], {'lock': False}),
    # check-platform-reqs
    ('platform-json', APP, ['check-platform-reqs', '--format=json'], {}),
    ('platform-json-provided', PLATFORM_OK, ['check-platform-reqs', '--format=json'], {}),
    ('platform-json-failed', PLATFORM, ['check-platform-reqs', '--format=json'], {}),
    ('platform-json-failed-no-dev', PLATFORM, ['check-platform-reqs', '--format=json', '--no-dev'], {}),
    # Only a missing extension: nothing in the JSON depends on this machine's PHP, so its layout is compared too.
    ('platform-json-missing-only', {'composer.json': j(manifest(require={'ext-pun-missing': '*'}, require_dev={}))},
     ['check-platform-reqs', '--format=json'], {}),
    ('platform-json-failed-no-dev-env', PLATFORM, ['check-platform-reqs', '--format=json'], {'env': {'COMPOSER_NO_DEV': '1'}}),
    ('platform-json-lock', PLATFORM, ['check-platform-reqs', '--format=json', '--lock'], {'installed': False}),
    ('platform-json-lock-no-dev', PLATFORM, ['check-platform-reqs', '--format=json', '--lock', '--no-dev'], {}),
    ('platform-json-no-vendor', APP, ['check-platform-reqs', '--format=json', '--no-dev'], {'installed': False}),
    ('platform-no-vendor-no-lock', APP, ['check-platform-reqs'], {'lock': False}),
    ('platform-text', PLATFORM, ['check-platform-reqs'], {}),
    # suggests
    ('suggests', PINNED, ['suggests'], {}),
    ('suggests-all', PINNED, ['suggests', '--all'], {}),
    ('suggests-by-suggestion', PINNED, ['suggests', '--by-suggestion'], {}),
    ('suggests-both', PINNED, ['suggests', '--by-suggestion', '--by-package', '--all'], {}),
    ('suggests-list', PINNED, ['suggests', '--list', '--all'], {}),
    ('suggests-no-dev', PINNED, ['suggests', '--all', '--no-dev'], {}),
    ('suggests-no-dev-excluded', PINNED, ['suggests', '--no-dev', 'acme/dev-tool'], {}),
    ('suggests-package', PINNED, ['suggests', 'acme/dev-tool'], {}),
    ('suggests-missing', PINNED, ['suggests', 'acme/nope', 'acme/other'], {}),
    ('suggests-no-lock', PINNED, ['suggests', '--all'], {'lock_removed': True}),
    # fund
    ('fund-json', PINNED, ['fund', '--format=json'], {}),
    ('fund-json-no-vendor', PINNED, ['fund', '--format=json'], {'installed': False}),
    ('fund-text', PINNED, ['fund'], {}),
    ('fund-bad-format', PINNED, ['fund', '--format=xml'], {}),
    # show
    ('show-json', PINNED, ['show', '--format=json'], {}),
    ('show-json-no-dev', PINNED, ['show', '--format=json', '--no-dev'], {}),
    # The environment turns options on as `BaseCommand::initialize` does: `COMPOSER_NO_DEV` --no-dev (PHP's truth, so
    # not `0`), `COMPOSER_IGNORE_PLATFORM_REQS` --ignore-platform-reqs, `COMPOSER_IGNORE_PLATFORM_REQ` the list.
    ('show-json-no-dev-env', PINNED, ['show', '--format=json'], {'env': {'COMPOSER_NO_DEV': '1'}}),
    ('show-json-no-dev-env-zero', PINNED, ['show', '--format=json'], {'env': {'COMPOSER_NO_DEV': '0'}}),
    ('outdated-json-no-dev-env', PINNED, ['outdated', '--format=json'], {'env': {'COMPOSER_NO_DEV': 'yes'}}),
    ('licenses-json-no-dev-env', APP, ['licenses', '--format=json'], {'env': {'COMPOSER_NO_DEV': '1'}}),
    ('suggests-no-dev-env', PINNED, ['suggests', '--all'], {'env': {'COMPOSER_NO_DEV': '1'}}),
    ('show-json-latest-ignore-platform-env', PINNED, ['show', '--format=json', '--latest', 'acme/extra'], {'env': {'COMPOSER_IGNORE_PLATFORM_REQS': '1'}}),
    ('show-json-latest-ignore-php-env', PINNED, ['show', '--format=json', '--latest', 'acme/extra'], {'env': {'COMPOSER_IGNORE_PLATFORM_REQ': 'php'}}),
    ('show-json-latest-ignore-php-env-flag', PINNED, ['show', '--format=json', '--latest', '--ignore-platform-req=ext-*', 'acme/extra'], {'env': {'COMPOSER_IGNORE_PLATFORM_REQ': 'php'}}),
    ('show-json-locked', PINNED, ['show', '--format=json', '--locked'], {'installed': False}),
    ('show-json-locked-no-dev-self', PINNED, ['show', '--format=json', '--locked', '--no-dev', '--self'], {}),
    ('show-json-self', PINNED, ['show', '--format=json', '--self'], {}),
    ('show-self-name-only', PINNED, ['show', '--self', '--name-only'], {}),
    ('show-json-name-only', PINNED, ['show', '--format=json', '--name-only'], {}),
    ('show-json-path', PINNED, ['show', '--format=json', '--path'], {}),
    ('show-json-direct', PINNED, ['show', '--format=json', '--direct'], {}),
    ('show-json-wildcard', PINNED, ['show', '--format=json', 'acme/*l*'], {}),
    ('show-json-missing-dir', PINNED, ['show', '--format=json'], {'missing_dir': 'acme/util'}),
    ('show-json-no-vendor', PINNED, ['show', '--format=json'], {'installed': False}),
    ('show-json-package', PINNED, ['show', '--format=json', 'acme/util'], {}),
    ('show-json-package-locked', PINNED, ['show', '--format=json', '--locked', 'acme/lib'], {}),
    ('show-json-replaced', PINNED, ['show', '--format=json', 'acme/old-util'], {}),
    ('show-json-package-version', PINNED, ['show', '--format=json', 'acme/lib', '^1.0'], {}),
    ('show-package-path', PINNED, ['show', '--path', 'acme/lib'], {}),
    # --all and --available with a package: its versions in the repositories (and with --all the installed and locked
    # ones), the installed version shown when no version is asked for, else the newest that matches.
    ('show-json-all-package', PINNED, ['show', '--format=json', '--all', 'acme/lib'], {}),
    ('show-json-available-package', PINNED, ['show', '--format=json', '--available', 'acme/lib'], {}),
    ('show-json-available-package-short', PINNED, ['show', '--format=json', '-a', 'acme/extra'], {}),
    ('show-json-all-package-version', PINNED, ['show', '--format=json', '--all', 'acme/lib', '^1.0'], {}),
    ('show-json-available-package-version', PINNED, ['show', '--format=json', '--available', 'acme/lib', '1.2.0'], {}),
    ('show-json-available-not-installed', PINNED, ['show', '--format=json', '--available', 'acme/conflicting'], {}),
    ('show-json-all-branch', PINNED, ['show', '--format=json', '--all', 'acme/branch'], {}),
    ('show-json-available-branch-alias', PINNED, ['show', '--format=json', '--available', 'acme/branch', '1.x-dev'], {}),
    ('show-json-all-no-vendor', PINNED, ['show', '--format=json', '--all', 'acme/lib'], {'installed': False}),
    ('show-json-available-no-vendor', PINNED, ['show', '--format=json', '--available', 'acme/lib'], {'installed': False}),
    ('show-json-available-no-lock', APP, ['show', '--format=json', '--available', 'acme/dev-tool'], {'lock': False}),
    ('show-json-all-package-latest', PINNED, ['show', '--format=json', '--all', '--latest', 'acme/lib'], {}),
    ('show-json-all-uppercase', PINNED, ['show', '--format=json', '--all', 'ACME/Lib'], {}),
    ('show-all-package-path', PINNED, ['show', '--all', '--path', 'acme/lib'], {}),
    ('show-all-missing', PINNED, ['show', '--all', 'nope/nope'], {}),
    ('show-available-platform', PINNED, ['show', '--available', 'ext-json'], {}),
    ('show-all-version-missing', PINNED, ['show', '--all', 'acme/lib', '^9.0'], {}),
    ('show-json-available-without-project', {}, ['show', '--format=json', '--available', 'acme/extra'],
     {'home_files': {'config.json': j({'repositories': [{'packagist.org': False}, {'type': 'package', 'package': PACKAGES}]})}}),
    ('show-json-available-without-project-latest', {}, ['show', '--format=json', '--available', '--latest', 'acme/extra'],
     {'home_files': {'config.json': j({'repositories': [{'packagist.org': False},
        {'type': 'package', 'url': 'HTTPS://Url.example.org/a', 'package': [pkg('x/a', '1.0.0')]},
        {'type': 'package', 'package': PACKAGES}, {'name': 'named', 'type': 'package', 'package': [pkg('x/b', '1.0.0')]},
        {'type': 'package', 'url': 'https://Url.example.org/a', 'package': [pkg('x/c', '1.0.0')]}]})}}),
    ('show-json-all-without-project', {}, ['show', '--format=json', '--all', 'acme/extra', '2.0.0'],
     {'home_files': {'config.json': j({'repositories': [{'packagist.org': False}, {'type': 'package', 'package': PACKAGES}]})}}),
    ('show-json-platform-provider', PROVIDER, ['show', '--format=json', 'ext-pun-nope'], {}),
    ('show-json-platform-provider-constraint', PROVIDER, ['show', '--format=json', 'ext-pun-nope', '^1.0'], {}),
    ('show-platform-provider-missed', PROVIDER, ['show', 'ext-pun-nope', '^2.0'], {}),
    ('show-json-platform-replacer', PROVIDER, ['show', '--format=json', 'lib-pun-gone'], {}),
    ('show-json-all-platform-provider', PROVIDER, ['show', '--format=json', '--all', 'ext-pun-nope'], {}),
    ('show-json-available-platform-provider', PROVIDER, ['show', '--format=json', '--available', 'ext-pun-nope'], {}),
    ('show-json-available-platform-provider-version', PROVIDER, ['show', '--format=json', '--available', 'ext-pun-nope', '^3.0'], {}),
    ('show-json-available-platform-provider-none', PROVIDER, ['show', '--format=json', '--available', 'ext-pun-nope'], {'installed': False}),
    ('show-json-all-installed-default-branch', DEFAULT_BRANCH, ['show', '--format=json', '--all', 'acme/lib'], {}),
    ('show-json-available-alias-tie', TIE, ['show', '--format=json', '--available', 'acme/tie'], {}),
    ('show-json-latest-off-platform', OFF_PLATFORM, ['show', '--format=json', '--latest'], {}),
    ('show-json-latest-off-platform-verbose', OFF_PLATFORM, ['show', '--format=json', '--latest', '-v'], {}),
    ('outdated-json-off-platform', OFF_PLATFORM, ['outdated', '--format=json'], {}),
    ('show-json-latest-off-platform-minor', OFF_PLATFORM, ['show', '--format=json', '--latest', '--minor-only'], {}),
    ('show-json-latest-off-platform-package', OFF_PLATFORM, ['show', '--format=json', '--latest', 'off/lib'], {}),
    ('show-json-latest-off-platform-ignored', OFF_PLATFORM, ['show', '--format=json', '--latest', '--ignore-platform-req=php'], {}),
    ('show-json-package-tree', PINNED, ['show', '--format=json', '--tree', 'acme/dev-tool'], {}),
    ('show-json-tree', PINNED, ['show', '--format=json', '--tree'], {}),
    ('show-json-latest', PINNED, ['show', '--format=json', '--latest'], {}),
    ('show-json-outdated', PINNED, ['show', '--format=json', '--outdated'], {}),
    ('show-json-outdated-strict', PINNED, ['show', '--format=json', '--outdated', '--strict'], {}),
    ('show-json-latest-minor', PINNED, ['show', '--format=json', '--latest', '--minor-only'], {}),
    ('show-json-latest-major', PINNED, ['show', '--format=json', '--latest', '--major-only'], {}),
    ('show-json-latest-patch', PINNED, ['show', '--format=json', '--latest', '--patch-only'], {}),
    ('show-json-outdated-ignore', PINNED, ['show', '--format=json', '--outdated', '--ignore=acme/dev*'], {}),
    ('show-json-latest-ignore-platform', PINNED, ['show', '--format=json', '--latest', '--ignore-platform-reqs', 'acme/extra'], {}),
    ('show-json-package-latest', PINNED, ['show', '--format=json', '--latest', 'acme/old'], {}),
    # `name+` leaves out only the upper bound: acme/extra's `php <7.0` lets a newer PHP through.
    ('show-json-latest-ignore-php-upper-bound', PINNED,
     ['show', '--format=json', '--latest', '--ignore-platform-req=php+', 'acme/extra'], {}),
    ('show-json-latest-ignore-upper-bound-glob', PINNED, ['show', '--format=json', '--latest', '--ignore-platform-req=ph*+'], {}),
    # The cooldown.
    ('show-json-latest-cooldown', COOL, ['show', '--format=json', '--latest'], COOL_POLICY),
    ('show-json-latest-cooldown-verbose', COOL, ['show', '--format=json', '--latest', '-v'], COOL_POLICY),
    ('show-json-latest-cooldown-by-age', COOL, ['show', '--format=json', '--latest', '--sort-by-age'], COOL_POLICY),
    ('show-json-outdated-cooldown', COOL, ['show', '--format=json', '--outdated'], COOL_POLICY),
    ('show-json-package-cooldown-earliest', COOL, ['show', '--format=json', '--latest', 'cool/a'], COOL_POLICY),
    ('show-json-package-cooldown-installed', COOL, ['show', '--format=json', '--latest', 'cool/c'], COOL_POLICY),
    ('show-json-package-cooldown-update', COOL, ['show', '--format=json', '--latest', 'cool/g'], COOL_POLICY),
    ('show-json-package-cooldown-ignored', COOL, ['show', '--format=json', '--latest', 'cool/e'], COOL_POLICY),
    ('show-json-latest-cooldown-period', COOL, ['show', '--format=json', '--latest', '--cooldown-period=36500 days'], {}),
    ('show-json-latest-cooldown-period-zero', COOL, ['show', '--format=json', '--latest', '--cooldown-period=0'], COOL_POLICY),
    ('show-json-latest-cooldown-period-seconds', COOL, ['show', '--format=json', '--latest', '--cooldown-period=3153600000'], {}),
    ('show-json-latest-cooldown-not-blocking', COOL, ['show', '--format=json', '--latest'], COOL_NOT_BLOCKING),
    ('show-json-latest-cooldown-period-not-blocking', COOL,
     ['show', '--format=json', '--latest', '--cooldown-period=36500 days'], COOL_NOT_BLOCKING),
    ('show-cooldown-period-invalid', COOL, ['show', '--latest', '--cooldown-period=soon'], {}),
    ('show-json-cooldown-without-latest', COOL, ['show', '--format=json'], COOL_POLICY),
    ('show-latest-cooldown', COOL, ['show', '--latest'], COOL_POLICY),
    ('show-latest-cooldown-by-age', COOL, ['show', '--latest', '--sort-by-age'], COOL_POLICY),
    ('show-latest-text', PINNED, ['show', '--latest'], {}),
    ('show-not-found', PINNED, ['show', 'acme/nope'], {}),
    ('show-platform-not-found', PINNED, ['show', 'php'], {}),
    ('show-not-direct', PINNED, ['show', '--direct', 'acme/util'], {}),
    ('show-tree-latest', PINNED, ['show', '--tree', '--latest'], {}),
    ('show-two-only', PINNED, ['show', '--minor-only', '--major-only'], {}),
    ('show-bad-format', PINNED, ['show', '--format=xml'], {}),
    ('show-self-package', PINNED, ['show', '--self', 'acme/lib'], {}),
    ('show-locked-no-lock', PINNED, ['show', '--locked'], {'lock': False}),
    ('info-json', PINNED, ['info', '--format=json', '--direct'], {}),
    # outdated
    ('outdated-json', PINNED, ['outdated', '--format=json'], {}),
    ('outdated-json-all', PINNED, ['outdated', '--format=json', '--all'], {}),
    ('outdated-json-strict', PINNED, ['outdated', '--format=json', '--strict'], {}),
    ('outdated-json-strict-up-to-date', APP, ['outdated', '--format=json', '--strict', 'acme/util'], {}),
    ('outdated-json-direct', PINNED, ['outdated', '--format=json', '--direct'], {}),
    ('outdated-json-locked', PINNED, ['outdated', '--format=json', '--locked', '--no-dev'], {}),
    ('outdated-json-patch', PINNED, ['outdated', '--format=json', '-p'], {}),
    ('outdated-json-ignore', PINNED, ['outdated', '--format=json', '--ignore', 'acme/old'], {}),
    ('outdated-json-cooldown', COOL, ['outdated', '--format=json'], COOL_POLICY),
    ('outdated-json-cooldown-strict', COOL, ['outdated', '--format=json', '--strict'], COOL_POLICY),
    ('outdated-json-cooldown-minor', COOL, ['outdated', '--format=json', '--minor-only'], COOL_POLICY),
    ('outdated-cooldown', COOL, ['outdated'], COOL_POLICY),
    # depends and prohibits
    ('depends', PINNED, ['depends', 'acme/util'], {}),
    ('depends-recursive', PINNED, ['depends', '--recursive', 'acme/util'], {}),
    ('depends-tree', PINNED, ['depends', '--tree', 'acme/util'], {}),
    ('depends-replaced', PINNED, ['depends', 'acme/old-util'], {}),
    ('depends-provided', PINNED, ['why', 'psr/log-implementation'], {}),
    ('depends-platform', PINNED, ['why', 'php'], {}),
    ('depends-locked', PINNED, ['depends', '--locked', 'acme/lib'], {'installed': False}),
    ('depends-none', PINNED, ['depends', 'acme/app'], {}),
    ('depends-not-found', PINNED, ['depends', 'acme/nope'], {}),
    ('depends-no-vendor', PINNED, ['depends', 'acme/lib'], {'installed': False}),
    ('depends-locked-no-lock', PINNED, ['depends', '--locked', 'acme/lib'], {'lock': False}),
    ('prohibits', PINNED, ['prohibits', 'acme/lib', '2.0.0'], {}),
    ('prohibits-tree', PINNED, ['why-not', '--tree', 'acme/lib', '2.0.0'], {}),
    ('prohibits-installed', PINNED, ['prohibits', 'acme/lib', '1.2.0'], {}),
    ('prohibits-platform', PINNED, ['prohibits', 'acme/extra', '2.0.0'], {}),
    ('prohibits-root-requires', PINNED, ['prohibits', 'acme/extra', '3.0.0'], {}),
    ('prohibits-does-not-require', PINNED, ['prohibits', 'acme/extra', '4.0.0'], {}),
    ('prohibits-php', PINNED, ['prohibits', 'php', '5.6'], {}),
    ('prohibits-unknown-version', PINNED, ['prohibits', 'acme/util', '9.0'], {}),
    ('prohibits-nothing', PINNED, ['prohibits', 'acme/util', '1.0.0'], {}),
    ('prohibits-locked', PINNED, ['prohibits', '--locked', 'acme/lib', '1.3.0'], {'installed': False}),
    # Composer opens the local repository whatever a command reads: a broken installed.json stops --locked too.
    ('show-locked-broken-installed', PINNED, ['show', '--locked'], {'after_lock': BROKEN_INSTALLED}),
    ('depends-locked-broken-installed', PINNED, ['depends', '--locked', 'acme/lib'], {'after_lock': BROKEN_INSTALLED}),
    ('prohibits-locked-broken-installed', PINNED, ['prohibits', '--locked', 'acme/lib', '1.3.0'],
     {'after_lock': BROKEN_INSTALLED}),
    ('platform-text-unknown-format', APP, ['check-platform-reqs', '--format=xml'], {}),
]


def composer(cwd, args, home, extra=None):
    env = {'PATH': os.environ['PATH'], 'HOME': home, 'COMPOSER_HOME': os.path.join(home, '.composer'),
           'COMPOSER_CACHE_DIR': os.path.join(home, '.cache'), 'COLUMNS': '500', **(extra or {})}
    return subprocess.run([*COMPOSER, '--no-interaction', *args], cwd=cwd, env=env, capture_output=True, text=True)


def write(dir, files):
    for path, content in files.items():
        full = os.path.join(dir, path)
        os.makedirs(os.path.dirname(full), exist_ok=True)
        with open(full, 'w') as f:
            f.write(content)


def installed_json(lock):
    """vendor/composer/installed.json as an install of `lock` writes it."""
    packages, dev = [], []
    for key in ('packages', 'packages-dev'):
        for p in lock[key]:
            p = dict(p)
            p['installation-source'] = 'dist'
            p['install-path'] = '../' + p['name']
            packages.append(p)
            if key == 'packages-dev':
                dev.append(p['name'])
    packages.sort(key=lambda p: p['name'])
    return {'packages': packages, 'dev': True, 'dev-package-names': dev}


def record(name, files, args, options):
    home = tempfile.mkdtemp(prefix='pun-inspect-home-')
    work = tempfile.mkdtemp(prefix='pun-inspect-')
    try:
        files = dict(files)
        write(work, files)
        if 'composer.json' in files and options.get('lock', True):
            r = composer(work, ['update', '--no-install', '--no-plugins', '--no-scripts', '--ignore-platform-reqs'], home)
            assert r.returncode == 0, (name, r.stderr)
            lock = json.load(open(os.path.join(work, 'composer.lock')))
            files['composer.lock'] = j(lock)
            if options.get('installed', True):
                files['vendor/composer/installed.json'] = j(installed_json(lock))
                # Composer counts a package as installed only when its directory is there.
                for p in lock['packages'] + lock['packages-dev']:
                    if p['name'] != options.get('missing_dir'):
                        files[f"vendor/{p['name']}/composer.json"] = j({'name': p['name']})
            files.update(options.get('after_lock', {}))
            if options.get('lock_removed'):
                del files['composer.lock']
                os.remove(os.path.join(work, 'composer.lock'))
            write(work, files)
        # Files of Composer's home, which the test writes where it points COMPOSER_HOME: `.composer` in the project.
        write(os.path.join(home, '.composer'), options.get('home_files', {}))
        r = composer(work, args, home, options.get('env'))
        files.update({f'.composer/{path}': content for path, content in options.get('home_files', {}).items()})
        here = lambda text: text.replace(os.path.realpath(work), '{dir}')
        case = {'name': name, 'files': files, 'args': args, 'exit': r.returncode, 'stdout': here(r.stdout),
                'stderr': here(r.stderr)}
        if options.get('env'):
            case['env'] = options['env']
        return case
    finally:
        shutil.rmtree(home)
        shutil.rmtree(work)


def main():
    version = subprocess.run([*COMPOSER, '--version'], capture_output=True, text=True).stdout
    assert 'Composer version 2.11.2 ' in version, version
    out = [record(case[0], case[1], case[2], case[3] if len(case) > 3 else {}) for case in CASES]
    with open(OUT, 'w') as f:
        json.dump(out, f, indent=1, ensure_ascii=False)
        f.write('\n')
    print(f'{OUT}: {len(out)} cases')


if __name__ == '__main__':
    main()
