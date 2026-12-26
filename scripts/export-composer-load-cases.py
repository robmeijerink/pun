#!/usr/bin/env python3
"""Write crates/pun-cli/tests/fixtures/composer_load.json, the manifest of crates/pun-cli/tests/composer_load.rs: what
Composer 2.11.2 does when a command loads a composer.json it refuses, for each command Pun has that loads one.

Composer checks the root as it loads it (`Factory::createComposer`): the file must be JSON (jsonlint describes an
error), match the schema as shipped (`validateSchema(LAX_SCHEMA)`), and load (`RootPackageLoader::load`: the name, the
version, each link's name and constraint, aliases, a root that requires itself). A command that requires the project
stops there with exit 1; one that only tries it (`tryComposer`) may go on without it. Each root below breaks one of
those, beside one Composer takes, and every command runs on each. A case records Composer's exit code and, when it
stopped with an exception, the lines of its message; a name that is no command gets Symfony's error, which lists the
commands close to it.

usage: scripts/export-composer-load-cases.py   (needs php 8.5 and the pinned .oracle/composer/composer.phar)
"""
import json, os, re, shutil, subprocess, tempfile

ROOT = os.path.dirname(os.path.dirname(os.path.abspath(__file__)))
PHAR = os.path.join(ROOT, '.oracle/composer/composer.phar')
OUT = os.path.join(ROOT, 'crates/pun-cli/tests/fixtures/composer_load.json')

PACKAGES = [{'name': 'acme/x', 'version': '1.0.0'}, {'name': 'acme/y', 'version': '1.0.0'}]
BASE = {'name': 'acme/app', 'repositories': [{'packagist.org': False}, {'type': 'package', 'package': PACKAGES}],
        'scripts': {'hello': 'echo hello', 'test2': 'echo 2', 'test10': 'echo 10', 'lint:fix': 'echo lint'}}


def root(**fields):
    m = dict(BASE)
    for k, v in fields.items():
        m[k.replace('_', '-')] = v
    return json.dumps(m, indent=4) + '\n'


# name: (composer.json, environment)
ROOTS = {
    'valid': (root(require={'acme/x': '^1.0'}), {}),
    'valid-no-name': (json.dumps({k: v for k, v in BASE.items() if k != 'name'}) + '\n', {}),
    'json-syntax': ('{\n    "name": "acme/app",\n}\n', {}),
    'json-empty': ('', {}),
    'json-list': ('[]\n', {}),
    'schema-name': (root(name='Acme App'), {}),
    'schema-type': (root(require='acme/x'), {}),
    'schema-custom-file': (root(name='Acme App'), {'COMPOSER': 'custom.json'}),
    'name-uppercase': (root(name='Acme/App'), {}),
    'replace-uppercase': (root(replace={'Acme/Part': '1.0'}), {}),
    'link-name': (root(require={'acme/x y': '*'}), {}),
    'require-constraint': (root(require={'acme/x': 'not a version'}), {}),
    'conflict-constraint': (root(conflict={'acme/y': 'nope'}), {}),
    'require-dev-constraint': (root(require_dev={'acme/y': '>>1'}), {}),
    'alias': (root(require={'acme/x': '1.0 as'}), {}),
    'requires-itself': (root(require={'acme/app': '*'}), {}),
    'version': (root(version='not a version'), {}),
    'root-version-env': (root(), {'COMPOSER_ROOT_VERSION': 'not a version'}),
    # `getRootVersionFromEnv` makes `1.2.3.4-dev` `1.2.3.4.x-dev`, which doesn't normalize.
    'root-version-env-dev': (root(), {'COMPOSER_ROOT_VERSION': '1.2.3.4-dev'}),
    # `Factory::loadComposerAuthEnv`, before the root loads: `COMPOSER_AUTH` must decode, and not to null.
    'auth-env': (root(), {'COMPOSER_AUTH': '{bad'}),
    'auth-env-null': (root(), {'COMPOSER_AUTH': 'null'}),
}

# (label, Composer's words, Pun's words)
COMMANDS = [
    ('dump-autoload', ['dump-autoload'], ['composer', 'dump-autoload']),
    ('run-script', ['run-script', 'hello'], ['composer', 'run-script', 'hello']),
    ('script', ['hello'], ['composer', 'hello']),
    ('exec', ['exec', '--list'], ['composer', 'exec', '--list']),
    ('config', ['config', 'name'], ['composer', 'config', 'name']),
    ('licenses', ['licenses'], ['composer', 'licenses']),
    ('check-platform-reqs', ['check-platform-reqs'], ['composer', 'check-platform-reqs']),
    ('suggests', ['suggests'], ['composer', 'suggests']),
    ('fund', ['fund'], ['composer', 'fund']),
    ('show', ['show'], ['composer', 'show']),
    ('show-self', ['show', '--self'], ['composer', 'show', '--self']),
    ('show-platform', ['show', '--platform'], ['composer', 'show', '--platform']),
    ('outdated', ['outdated'], ['composer', 'outdated']),
    ('depends', ['depends', 'php'], ['composer', 'depends', 'php']),
    ('prohibits', ['prohibits', 'php', '99'], ['composer', 'prohibits', 'php', '99']),
    ('audit', ['audit'], ['composer', 'audit']),
    ('status', ['status'], ['composer', 'status']),
    ('reinstall', ['reinstall', 'acme/x'], ['composer', 'reinstall', 'acme/x']),
    ('bump', ['bump', '--dry-run'], ['composer', 'bump', '--dry-run']),
    ('clear-cache', ['clear-cache'], ['composer', 'clear-cache']),
    ('about', ['about'], ['composer', 'about']),
    ('policy', ['policy', 'add-source', 'mine', 'url', 'https://example.org/list.json'], ['composer', 'policy', 'add-source', 'mine', 'url', 'https://example.org/list.json']),
    # `global` runs its command in Composer's home without loading the project here.
    ('global', ['global', 'config', 'cache-dir'], ['composer', 'global', 'config', 'cache-dir']),
    ('install', ['install', '--dry-run'], ['install', '--dry-run']),
    ('update', ['update', '--dry-run'], ['update', '--dry-run']),
    ('require', ['require', 'acme/y', '--dry-run'], ['require', 'acme/y', '--dry-run']),
    ('remove', ['remove', 'acme/x', '--dry-run'], ['remove', 'acme/x', '--dry-run']),
    # A name that is no command: Symfony's error, with the commands close to it.
    ('typo', ['dumpautolod'], ['composer', 'dumpautolod']),
    ('typo-script', ['helo'], ['composer', 'helo']),
    ('typo-no-plugins', ['dumpautolod', '--no-plugins'], ['composer', 'dumpautolod', '--no-plugins']),
    # Composer's `Application` takes `--no-plugins` before the command's name too.
    ('no-plugins-first', ['--no-plugins', 'licenses'], ['composer', '--no-plugins', 'licenses']),
    ('no-plugins-first-list', ['--no-plugins', 'list'], ['composer', '--no-plugins', 'list']),
    ('typo-natural', ['est'], ['composer', 'est']),
    # A name that starts one command (an alias of it counting as that command) is that command; one that starts
    # several is ambiguous; each part of a namespaced name starts the part it matches.
    ('abbreviation', ['dump'], ['composer', 'dump']),
    ('abbreviation-install', ['inst', '--dry-run'], ['composer', 'inst', '--dry-run']),
    ('abbreviation-alias', ['up', '--dry-run'], ['composer', 'up', '--dry-run']),
    ('abbreviation-script', ['hell'], ['composer', 'hell']),
    ('ambiguous', ['te'], ['composer', 'te']),
    ('namespace', ['lint:f'], ['composer', 'lint:f']),
    ('namespace-unknown', ['lnt:fix'], ['composer', 'lnt:fix']),
    ('namespace-only', ['lint'], ['composer', 'lint']),
    ('hidden', ['_'], ['composer', '_']),
    # `help` looks the command up as `find` does; it and `list` load the plugins' commands, so the project.
    ('help', ['help', 'show'], ['composer', 'help', 'show']),
    ('help-abbreviation', ['help', 'sh'], ['composer', 'help', 'sh']),
    ('help-unknown', ['help', 'nope'], ['composer', 'help', 'nope']),
    ('list', ['list'], ['composer', 'list']),
]


def exception_message(stderr):
    """The lines of Composer's exception block (each `In X line N:` and its message), without the command's usage
    (its name, then its options in `[` or its arguments in `<`; its name alone for a command that takes neither). The
    block's own lines are indented, so an unindented word is the usage."""
    lines = stderr.splitlines()
    start = next((i for i, l in enumerate(lines) if re.match(r'^In \S+ line \d+:$', l)), None)
    if start is None:
        return None
    message = []
    for line in lines[start + 1:]:
        if re.match(r'^[\w:.-]+ [\[<]', line) or re.fullmatch(r'[\w:.-]+', line) or line.startswith('Exception trace:'):
            break
        text = line[2:].rstrip() if line.startswith('  ') else line.rstrip()
        if re.match(r'^In \S+ line \d+:$', text):
            continue
        if text and not re.fullmatch(r'\[[\w\\]+\]', text):
            message.append(text)
    return message


def record(root_name, command):
    text, env_extra = ROOTS[root_name]
    label, words, _ = command
    work = tempfile.mkdtemp(prefix='pun-load-')
    home = tempfile.mkdtemp(prefix='pun-load-home-')
    try:
        file = env_extra.get('COMPOSER', 'composer.json')
        with open(os.path.join(work, file), 'w') as f:
            f.write(text)
        os.makedirs(os.path.join(work, 'vendor/composer'))
        with open(os.path.join(work, 'vendor/composer/installed.json'), 'w') as f:
            f.write('{"packages": [], "dev": true, "dev-package-names": []}\n')
        env = {'PATH': os.environ['PATH'], 'HOME': home, 'COMPOSER_HOME': os.path.join(home, '.composer'),
               'COMPOSER_CACHE_DIR': os.path.join(home, '.cache'), 'COLUMNS': '500', **env_extra}
        r = subprocess.run(['php', PHAR, '--no-interaction', *words], cwd=work, env=env, capture_output=True, text=True,
                           stdin=subprocess.DEVNULL, timeout=120)
        case = {'root': root_name, 'command': label, 'exit': r.returncode}
        # The project's directory, as Composer names it (its real path), is `{dir}`.
        stderr = r.stderr.replace(os.path.realpath(work), '{dir}').replace(work, '{dir}')
        message = exception_message(stderr) if r.returncode != 0 else None
        if message is not None:
            case['message'] = message
        elif r.returncode != 0:
            # Without the command's usage, which Symfony prints after its own errors.
            case['stderr'] = [l.strip() for l in stderr.splitlines()
                              if l.strip() and not re.match(r'^[\w:.-]+ [\[<]', l)]
        return case
    finally:
        shutil.rmtree(work)
        shutil.rmtree(home)


def main():
    version = subprocess.run(['php', PHAR, '--version'], capture_output=True, text=True).stdout
    assert 'Composer version 2.11.2 ' in version, version
    cases = [record(r, c) for r in ROOTS for c in COMMANDS]
    out = {
        'roots': {name: {'composer.json': text, 'env': env} for name, (text, env) in ROOTS.items()},
        'commands': {label: pun for label, _, pun in COMMANDS},
        'cases': cases,
    }
    with open(OUT, 'w') as f:
        json.dump(out, f, indent=1, ensure_ascii=False)
        f.write('\n')
    print(f'{OUT}: {len(cases)} cases')


if __name__ == '__main__':
    main()
