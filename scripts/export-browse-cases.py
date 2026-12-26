#!/usr/bin/env python3
"""Write crates/pun-cli/tests/fixtures/browse.json, the manifest of crates/pun-cli/tests/browse.rs: what
`composer browse` 2.11.2 (.oracle/composer, the Composer the plugin host pins) prints and opens for small projects.

Each case is a set of files in the project (`files`) and in COMPOSER_HOME (`home_files`, by default a config.json that
turns packagist.org off, so nothing goes over the network), and the words after `composer`, run in a fresh temporary
directory with a fresh HOME, COMPOSER_ROOT_VERSION=1.0.0 and COLUMNS=500, without a terminal on stdin. The packages come
from `package` repositories and from vendor/composer/installed.json. `PATH` starts with a directory whose `xdg-open`
adds the words it gets to `opened.txt` in the directory it runs in, which Composer opens a URL with; with `opener`
`none`, `PATH` has nothing but `which`, so Composer finds no opener. The project's directory is written `{dir}`. A case
records `exit`, `stdout` and `stderr`, `opened` (what `xdg-open` got, each call in turn, or null), and `message` (the lines of Composer's
error) when it stops with one, which Pun prints as its own run error (exit 2). COMPOSER_HOME is written `{home}`.

usage: scripts/export-browse-cases.py   (needs php 8.5 and .oracle/composer from scripts/oracle.sh)
"""
import json, os, re, shutil, subprocess, tempfile

ROOT = os.path.dirname(os.path.dirname(os.path.abspath(__file__)))
PHAR = os.path.join(ROOT, '.oracle/composer/composer.phar')
OUT = os.path.join(ROOT, 'crates/pun-cli/tests/fixtures/browse.json')
OPENER = '#!/bin/sh\nprintf \'%s\\n\' "$@" >> opened.txt\n'


def j(value):
    return json.dumps(value, indent=4) + '\n'


# The packages of the repository: each way a package names its URLs, and a package with two versions, the first of
# which names none.
REMOTE = [
    {'name': 'acme/remote', 'version': '1.0.0', 'support': {'source': 'https://github.com/acme/remote'},
     'homepage': 'https://remote.example.org'},
    {'name': 'acme/source-only', 'version': '1.0.0',
     'source': {'type': 'git', 'url': 'https://github.com/acme/source-only.git', 'reference': 'abc'}},
    {'name': 'acme/homepage-only', 'version': '1.0.0', 'homepage': 'https://homepage-only.example.org'},
    {'name': 'acme/nothing', 'version': '1.0.0'},
    {'name': 'acme/bad-url', 'version': '1.0.0', 'support': {'source': 'not a url'},
     'homepage': 'https://bad-url.example.org'},
    {'name': 'acme/empty-source', 'version': '1.0.0', 'support': {'source': ''},
     'homepage': 'https://empty-source.example.org'},
    {'name': 'acme/versions', 'version': '2.0.0'},
    {'name': 'acme/versions', 'version': '1.0.0', 'homepage': 'https://versions.example.org/1'},
    {'name': 'acme/lib', 'version': '1.0.0', 'support': {'source': 'https://github.com/acme/lib-from-repository'}},
    # `PackageRepository` loads through `ValidatingArrayLoader`, which drops a support URL or homepage that isn't http
    # or https (`filterUrl`), though `filter_var` would take it.
    {'name': 'acme/ftp-source', 'version': '1.0.0', 'support': {'source': 'ftp://example.com/acme'},
     'homepage': 'https://ftp-source.example.org'},
    {'name': 'acme/ftp-homepage', 'version': '1.0.0', 'homepage': 'ftp://ftp-homepage.example.org'},
]
# A path repository, whose packages no loader validates.
PATH_PACKAGE = {'name': 'acme/path-package', 'version': '1.0.0', 'support': {'source': 'not a url'},
                'homepage': 'https://path-package.example.org'}
REPOSITORIES = [{'type': 'package', 'package': REMOTE},
                {'type': 'path', 'url': 'packages/*', 'options': {'symlink': False}}, {'packagist.org': False}]
ROOT_JSON = {'name': 'acme/app', 'homepage': 'https://app.example.org', 'support': {'source': 'https://github.com/acme/app'},
             'repositories': REPOSITORIES}


def installed(name, **fields):
    return {'name': name, 'version': '1.0.0', 'version_normalized': '1.0.0.0', 'type': 'library',
            'install-path': f'../{name}', **fields}


# Installed packages whose `support.source` is no string, which no loader checks here: PHP reads it as true or false,
# and only a false one leaves the homepage to be tried.
ODD_SOURCES = {'number': 5, 'zero': 0, 'list': ['https://list.example.org'], 'empty-list': [], 'object': {},
               'true': True, 'false': False, 'null': None}
ODD = [installed(f'acme/odd-{name}', support={'source': value}, homepage=f'https://odd-{name}.example.org')
       for name, value in ODD_SOURCES.items()]

# Installed: a package of its own, one the repository also has (with another URL), and one whose directory is gone,
# which Composer leaves out of its local repository.
INSTALLED = {'packages': [installed('acme/installed', support={'source': 'https://github.com/acme/installed'}),
                          installed('acme/lib', support={'source': 'https://github.com/acme/lib-installed'}),
                          installed('acme/gone', homepage='https://gone.example.org'),
                          installed('acme/installed-bad', support={'source': 'not a url'},
                                    homepage='https://installed-bad.example.org'),
                          *ODD],
             'dev': True, 'dev-package-names': []}
PROJECT = {'composer.json': j(ROOT_JSON), 'vendor/composer/installed.json': j(INSTALLED),
           'vendor/acme/installed/README': 'installed\n', 'vendor/acme/lib/README': 'lib\n',
           'vendor/acme/installed-bad/README': 'installed-bad\n', 'packages/path-package/composer.json': j(PATH_PACKAGE),
           **{f'vendor/acme/odd-{name}/README': f'{name}\n' for name in ODD_SOURCES}}
GLOBAL_REPOSITORIES = {'config.json': j({'repositories': REPOSITORIES})}
LAZY = {'composer.json': j({'name': 'acme/lazy', 'repositories': [{'type': 'package', 'package': REMOTE[:1]},
                                                                   {'type': 'path', 'url': 'missing/*'},
                                                                   {'packagist.org': False}]})}

# (name, project files, words, opener, COMPOSER_HOME files, environment)
CASES = [
    # The installed packages before the repositories, and a package whose directory is gone looked up in them.
    ('show-installed', PROJECT, ['browse', '--show', 'acme/installed']),
    ('show-installed-first', PROJECT, ['browse', '--show', 'acme/lib']),
    ('show-installed-gone', PROJECT, ['browse', '--show', 'acme/gone']),
    # `support.source`, else the source's URL, else (or with --homepage) the homepage; a URL filter_var refuses.
    ('show-repository', PROJECT, ['browse', '-s', 'acme/remote']),
    ('show-homepage', PROJECT, ['browse', '-s', '-H', 'acme/remote']),
    ('show-homepage-long', PROJECT, ['browse', '--show', '--homepage', 'acme/remote']),
    ('show-source-url', PROJECT, ['browse', '-s', 'acme/source-only']),
    ('show-homepage-fallback', PROJECT, ['browse', '-s', 'acme/homepage-only']),
    ('show-homepage-missing', PROJECT, ['browse', '-s', '-H', 'acme/source-only']),
    ('show-nothing', PROJECT, ['browse', '-s', 'acme/nothing']),
    ('show-bad-url', PROJECT, ['browse', '-s', 'acme/bad-url']),
    ('show-empty-source', PROJECT, ['browse', '-s', 'acme/empty-source']),
    ('show-versions', PROJECT, ['browse', '-s', 'acme/versions']),
    # What the package repository's loader drops, and what the installed packages and a path repository keep.
    ('show-ftp-source', PROJECT, ['browse', '-s', 'acme/ftp-source']),
    ('show-ftp-homepage', PROJECT, ['browse', '-s', '-H', 'acme/ftp-homepage']),
    ('show-installed-bad-url', PROJECT, ['browse', '-s', 'acme/installed-bad']),
    ('show-path-bad-url', PROJECT, ['browse', '-s', 'acme/path-package']),
    *[(f'show-odd-{name}', PROJECT, ['browse', '-s', f'acme/odd-{name}']) for name in ODD_SOURCES],
    # Packages no repository has, several at once, and a name in capitals.
    ('show-not-found', PROJECT, ['browse', '-s', 'acme/missing']),
    ('show-not-found-homepage', PROJECT, ['browse', '-s', '-H', 'acme/missing']),
    ('show-several', PROJECT, ['browse', '-s', 'acme/remote', 'acme/missing', 'acme/installed', 'acme/nothing']),
    ('show-uppercase', PROJECT, ['browse', '-s', 'Acme/Remote']),
    ('show-uppercase-missing', PROJECT, ['browse', '-s', 'Acme/Missing']),
    # Without a package, the root package's; and the root package by its name.
    ('show-root', PROJECT, ['browse', '-s']),
    ('show-root-homepage', PROJECT, ['browse', '-s', '-H']),
    ('show-root-by-name', PROJECT, ['browse', '-s', 'acme/app']),
    ('show-root-without-urls', {'composer.json': j({'name': 'acme/bare', 'repositories': [{'packagist.org': False}]})}, ['browse', '-s']),
    ('show-root-without-name', {'composer.json': j({'homepage': 'https://no-name.example.org', 'repositories': [{'packagist.org': False}]})}, ['browse', '-s']),
    ('home-alias', PROJECT, ['home', '-s', 'acme/remote']),
    # Composer initializes a repository only when the lookup gets to it: a path repository whose directory is missing
    # stops it only then.
    ('lazy-repositories', LAZY, ['browse', '-s', 'acme/remote']),
    ('lazy-repositories-reached', LAZY, ['browse', '-s', 'acme/absent']),
    # Without a project, or with one Composer refuses: the global config's repositories; none to name without a package.
    ('no-project', {}, ['browse', '-s', 'acme/remote'], 'fake', GLOBAL_REPOSITORIES),
    ('no-project-no-package', {}, ['browse']),
    ('no-project-file-no-package', {}, ['browse'], 'fake', None, {'COMPOSER': 'custom.json'}),
    ('refused-project', {'composer.json': j({'name': 5, 'repositories': [{'packagist.org': False}]})}, ['browse', '-s', 'acme/remote'], 'fake', GLOBAL_REPOSITORIES),
    ('refused-project-no-package', {'composer.json': j({'name': 5})}, ['browse']),
    ('json-syntax', {'composer.json': '{\n'}, ['browse', '-s', 'acme/remote']),
    # Opened with xdg-open, each URL in turn; without an opener, Composer's line.
    ('opens', PROJECT, ['browse', 'acme/remote']),
    ('opens-homepage', PROJECT, ['browse', '-H', 'acme/remote']),
    ('opens-several', PROJECT, ['browse', 'acme/remote', 'acme/missing', 'acme/installed']),
    ('opens-without-opener', PROJECT, ['browse', 'acme/remote'], 'none'),
]


def exception_message(stderr):
    """The lines of Composer's exception block, without the command's usage; or the lines of the error Composer prints
    without one where it can't load the project it requires."""
    lines = stderr.splitlines()
    start = next((i for i, l in enumerate(lines) if re.match(r'^In \S+ line \d+:$', l)), None)
    if start is None:
        if 'Composer could not find' in stderr:
            return [line for line in lines if line]
        return None
    message = []
    for line in lines[start + 1:]:
        if re.match(r'(browse|home) \[', line) or line.startswith('Exception trace:'):
            break
        text = line[2:].rstrip() if line.startswith('  ') else line.rstrip()
        if text and not re.match(r'^In \S+ line \d+:$', text):
            message.append(text)
    return message


def record(name, files, args, opener='fake', home_files=None, extra_env=None):
    home = tempfile.mkdtemp(prefix='pun-browse-home-')
    work = tempfile.mkdtemp(prefix='pun-browse-')
    bin_dir = tempfile.mkdtemp(prefix='pun-browse-bin-')
    composer_home = os.path.join(home, '.composer')
    try:
        for base, contents in ((work, files), (composer_home, HOME_FILES if home_files is None else home_files)):
            for path, content in contents.items():
                file = os.path.join(base, path)
                os.makedirs(os.path.dirname(file), exist_ok=True)
                with open(file, 'w') as f:
                    f.write(content)
        if opener == 'fake':
            with open(os.path.join(bin_dir, 'xdg-open'), 'w') as f:
                f.write(OPENER)
            os.chmod(os.path.join(bin_dir, 'xdg-open'), 0o755)
            path = bin_dir + ':' + os.environ['PATH']
        else:
            os.symlink(shutil.which('which'), os.path.join(bin_dir, 'which'))
            path = bin_dir
        env = {'PATH': path, 'HOME': home, 'COMPOSER_HOME': composer_home,
               'COMPOSER_CACHE_DIR': os.path.join(home, '.cache'), 'COMPOSER_ROOT_VERSION': '1.0.0', 'COLUMNS': '500',
               **(extra_env or {})}
        r = subprocess.run([shutil.which('php'), PHAR, '--no-interaction', *args], cwd=work, env=env,
                           capture_output=True, text=True, stdin=subprocess.DEVNULL, timeout=120)
        placeholders = lambda text: (text.replace(os.path.realpath(work), '{dir}').replace(work, '{dir}')
                                     .replace(os.path.realpath(composer_home), '{home}').replace(composer_home, '{home}'))
        opened_file = os.path.join(work, 'opened.txt')
        opened = open(opened_file).read() if os.path.exists(opened_file) else None
        case = {'name': name, 'files': files, 'home_files': home_files, 'env': extra_env or {}, 'args': args, 'opener': opener,
                'exit': r.returncode, 'stdout': placeholders(r.stdout), 'stderr': placeholders(r.stderr),
                'opened': opened}
        message = exception_message(case['stderr'])
        if message is not None and r.returncode != 0:
            case['message'] = message
            case['stderr'] = ''
        return case
    finally:
        shutil.rmtree(home)
        shutil.rmtree(work)
        shutil.rmtree(bin_dir)


HOME_FILES = {'config.json': j({'repositories': [{'packagist.org': False}]})}


def main():
    version = subprocess.run(['php', PHAR, '--version'], capture_output=True, text=True).stdout
    assert 'Composer version 2.11.2 ' in version, version
    cases = [record(*c) for c in CASES]
    with open(OUT, 'w') as f:
        json.dump({'cases': cases}, f, indent=1, ensure_ascii=False)
        f.write('\n')
    print(f'{OUT}: {len(cases)} cases')


if __name__ == '__main__':
    main()
