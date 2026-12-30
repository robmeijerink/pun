#!/usr/bin/env python3
"""Write crates/pun-cli/tests/fixtures/search.json, the manifest of crates/pun-cli/tests/search.rs: what
`composer search` 2.11.2 (.oracle/composer, the Composer the plugin host pins) finds and prints for small projects.

The repositories: a `package` repository and the installed packages (vendor/composer/installed.json), which Composer
searches itself, and three local Composer repositories this script serves, as the test does, from `SERVED`: one with
a search API (`search`) and a package list (`list`), one with only a list, and one that names its packages
(`available-packages`). The search API answers from `SEARCH` by query and type, and the list filters its names by
`vendor` and `filter` (`*` matching anything). The project's files (`files`, `{url}` for the server) and the words
after `composer` run in a fresh temporary directory with a fresh HOME and COMPOSER_HOME (packagist.org off, unless the
case gives `home_files`), COMPOSER_ROOT_VERSION=1.0.0 and COLUMNS=500 (unless `env` says otherwise), without a terminal
on stdin. The queries leave out the platform's extensions and libraries, which differ between systems; the platform's
`composer` packages are the same everywhere. A case records `exit`, `stdout` and `stderr`, and `message` (the lines
of Composer's error) when it stops with one, which Pun prints as its own run error (exit 2).

usage: scripts/export-search-cases.py   (needs php 8.5 and .oracle/composer from scripts/oracle.sh)
"""
import http.server, json, os, re, shutil, subprocess, tempfile, threading, urllib.parse
from fnmatch import fnmatchcase

ROOT = os.path.dirname(os.path.dirname(os.path.abspath(__file__)))
PHAR = os.path.join(ROOT, '.oracle/composer/composer.phar')
OUT = os.path.join(ROOT, 'crates/pun-cli/tests/fixtures/search.json')


def j(value):
    return json.dumps(value, indent=4) + '\n'


LISTED = ['acme/widget', 'acme/widget-pro', 'acme/thing', 'Beta/Gadget', 'beta/tool', 'gamma/widget']
# The files the server holds, by path; `/search.json` and `list.json` with a query are answered apart.
SERVED = {
    '/packages.json': {'metadata-url': '/p2/%package%.json', 'search': '/search.json?q=%query%&type=%type%',
                       'list': '/list.json'},
    '/list.json': {'packageNames': LISTED},
    '/listed/packages.json': {'metadata-url': '/listed/p2/%package%.json', 'list': '/listed/list.json'},
    '/listed/list.json': {'packageNames': ['delta/widget', 'delta/whatever', 'epsilon/widget']},
    '/named/packages.json': {'metadata-url': '/named/p2/%package%.json',
                             'available-packages': ['Zeta/Widget', 'zeta/other', 'zeta/widget']},
    # Neither a list nor names; only packages of its own, which a search doesn't read.
    '/bare/packages.json': {'metadata-url': '/bare/p2/%package%.json'},
    # A search API the server doesn't have.
    '/broken/packages.json': {'metadata-url': '/broken/p2/%package%.json', 'search': '/missing-search.json?q=%query%'},
    # A search API whose answer carries warnings, and two lists with the same one, which Composer prints once.
    '/warned/packages.json': {'metadata-url': '/warned/p2/%package%.json', 'search': '/warned/search.json?q=%query%'},
    '/shared1/packages.json': {'metadata-url': '/shared1/p2/%package%.json', 'list': '/shared1/list.json'},
    '/shared1/list.json': {'packageNames': ['kappa/widget'], 'warning': 'The same warning from both lists'},
    '/shared2/packages.json': {'metadata-url': '/shared2/p2/%package%.json', 'list': '/shared2/list.json'},
    '/shared2/list.json': {'packageNames': ['lambda/widget'], 'warning': 'The same warning from both lists'},
    # Search APIs that answer with an error and a JSON body, which Composer quotes (its first 200 bytes).
    '/json-error/packages.json': {'metadata-url': '/json-error/p2/%package%.json', 'search': '/json-error/search.json?q=%query%'},
    '/json-short/packages.json': {'metadata-url': '/json-short/p2/%package%.json', 'search': '/json-short/search.json?q=%query%'},
    '/locked/packages.json': {'metadata-url': '/locked/p2/%package%.json', 'search': '/locked/search.json?q=%query%'},
    '/inline/packages.json': {'metadata-url': '/inline/p2/%package%.json',
                              'packages': {'theta/widget': {'1.0.0': {'name': 'theta/widget', 'version': '1.0.0'}}}},
}
# The answers of the search APIs that fail: their status and JSON body.
ERRORS = {
    '/json-error/search.json': (400, json.dumps({'status': 'error', 'message': 'The search is down: ' + 'x' * 250})),
    '/json-short/search.json': (403, json.dumps({'message': 'Forbidden here'})),
    '/locked/search.json': (401, json.dumps({'message': 'Log in first'})),
}
# Whole answers of a search API, by path, query and type.
BODIES = {
    ('/warned/search.json', 'widget', ''): {
        'results': [{'name': 'iota/widget', 'description': 'With warnings'}],
        'warning': 'Search is \u001b[31mslow\u001b[0m today', 'warning-versions': '>=2.0',
        'info': 'Only for Composer 1', 'info-versions': '<2.0',
        'warnings': [{'message': 'Listed\x1b[2J \x1b]0;title\x07warning', 'versions': '>=2.11'}, {'message': 'Old Composer only', 'versions': '<2'}],
        'infos': [{'message': 'Listed info', 'versions': '*'}],
    },
}
# The search API's answers, by query and type.
SEARCH = {
    # What a repository could send to drive the terminal, or to break the text output.
    ('codes', ''): [
        {'name': 'evil/clear', 'description': '\x1b[2J\x1b[Hwiped \x1b]8;;http://x\x07link\x1b]8;;\x07 \x1bc end'},
        {'name': 'evil/return', 'description': 'safe\rFAKE\tTab \x08back'},
        {'name': 'evil/na\x1b[31mme', 'description': 'A coloured name'},
        {'name': 'evil/unended', 'description': 'An unended \x1b]0;title'},
        {'name': 'evil/cut', 'description': 'a' + '\u00e9' * 60},
        {'name': 'evil/cut', 'description': '\u00e9' * 60},
    ],
    # Only for the text output: Composer takes the tags out of its JSON too, which leaves `\<`, not valid JSON.
    ('tagged', ''): [{'name': 'evil/tag', 'description': '<error>tagged</error> \\<b>'}],
    ('widget', ''): [
        {'name': 'acme/widget', 'description': 'A widget from the search API', 'url': 'https://example.org/acme/widget',
         'repository': 'https://github.com/acme/widget', 'downloads': 1200, 'favers': 3},
        {'name': 'acme/widget-pro', 'description': 'The widget, abandoned', 'url': 'https://example.org/acme/widget-pro',
         'repository': 'https://github.com/acme/widget-pro', 'downloads': 5, 'favers': 0, 'abandoned': 'acme/widget'},
        {'name': 'acme/widget-virtual', 'description': 'Virtual', 'virtual': True},
        {'name': 'gamma/widget', 'description': 'Gamma widget, abandoned for nothing', 'abandoned': True},
    ],
    ('widget', 'project'): [{'name': 'acme/widget-project', 'description': 'A widget project'}],
    ('widget thing', ''): [{'name': 'acme/thing', 'description': 'Words, as one query'}],
    ('abandoned-values', ''): [{'name': f'acme/abandoned-{n}', 'description': n, 'abandoned': v}
                               for n, v in (('zero', 0), ('empty-list', []), ('object', {'x': 1}), ('zero-string', '0'),
                                            ('false', False))],
    ('longname', ''): [{'name': 'acme/' + 'n' * 90, 'description': 'A name past the width leaves less than nothing'}],
    ('long', ''): [{'name': 'acme/long', 'description': 'A description long enough to be cut at a width of eighty: '
                    + 'it goes on and on, past the end of the line'},
                   {'name': 'acme/long-abandoned', 'abandoned': 'acme/long',
                    'description': 'An abandoned package whose description is cut earlier, by the warning tags'}],
}

PACKAGE_REPOSITORY = {'type': 'package', 'package': [
    {'name': 'acme/widget', 'version': '1.0.0', 'description': 'A widget from the package repository',
     'keywords': ['gizmo', 'tool']},
    {'name': 'acme/widget', 'version': '2.0.0', 'description': 'A newer widget'},
    {'name': 'acme/sprocket', 'version': '1.0.0', 'type': 'Project', 'description': 'Turns widgets'},
    {'name': 'beta/gadget', 'version': '1.0.0', 'keywords': ['widget'], 'abandoned': True},
    {'name': 'beta/old', 'version': '1.0.0', 'description': 'Replaced', 'abandoned': 'beta/new'},
    {'name': 'beta/nulled', 'version': '1.0.0', 'description': 'Abandoned null', 'abandoned': None},
    {'name': 'gamma/branch', 'version': 'dev-main', 'description': 'With a branch alias',
     'extra': {'branch-alias': {'dev-main': '1.x-dev'}}},
]}


def installed(name, **fields):
    return {'name': name, 'version': '1.0.0', 'version_normalized': '1.0.0.0', 'type': 'library',
            'install-path': f'../{name}', **fields}


INSTALLED = {'packages': [installed('Acme/Installed-Widget', description='Installed here'),
                          installed('omega/library', description='Installed, no match'),
                          installed('omega/numbered', description='A number among its keywords',
                                    keywords=[424242, 'counted'], abandoned='0')],
             'dev': True, 'dev-package-names': []}
REPOSITORIES = [PACKAGE_REPOSITORY, {'type': 'composer', 'url': '{url}'},
                {'type': 'composer', 'url': '{url}/listed'}, {'type': 'composer', 'url': '{url}/named'},
                {'packagist.org': False}]
PROJECT = {'composer.json': j({'name': 'acme/app', 'repositories': REPOSITORIES, 'config': {'secure-http': False}}),
           'vendor/composer/installed.json': j(INSTALLED), 'vendor/Acme/Installed-Widget/README': 'x\n',
           'vendor/omega/library/README': 'x\n', 'vendor/omega/numbered/README': 'x\n'}
GLOBAL = {'config.json': j({'repositories': REPOSITORIES, 'config': {'secure-http': False}})}


def project(*repositories):
    return {'composer.json': j({'name': 'acme/app', 'repositories': [*repositories, {'packagist.org': False}],
                                'config': {'secure-http': False}})}


ONLY = project({'type': 'composer', 'url': '{url}/listed', 'only': ['delta/*']})
EXCLUDE = project({'type': 'composer', 'url': '{url}/listed', 'exclude': ['delta/whatever']})
BROKEN = project({'type': 'composer', 'url': '{url}/broken'})
WARNED = project({'type': 'composer', 'url': '{url}/warned'}, {'type': 'composer', 'url': '{url}/shared1'},
                 {'type': 'composer', 'url': '{url}/shared2'})
JSON_ERROR = project({'type': 'composer', 'url': '{url}/json-error'})
JSON_SHORT = project({'type': 'composer', 'url': '{url}/json-short'})
LOCKED = project({'type': 'composer', 'url': '{url}/locked'})
UNLISTED = project({'type': 'composer', 'url': '{url}/bare'}, {'type': 'composer', 'url': '{url}/inline'})
# A git repository the case makes (`git`), tagged 1.0.0, as a vcs repository.
VCS = {**project({'type': 'vcs', 'url': '{dir}/vcs/omega-widget'}),
       'vcs/omega-widget/composer.json': j({'name': 'omega/widget', 'description': 'From a git repository'})}
NARROW = {'COLUMNS': '60'}

# (name, project files, words, environment, COMPOSER_HOME files, git repositories to make)
CASES = [
    # Full text: the installed packages, the package repository (names, keywords, descriptions), the search API.
    ('fulltext', PROJECT, ['search', 'widget']),
    ('fulltext-json', PROJECT, ['search', 'widget', '--format=json']),
    ('fulltext-words', PROJECT, ['search', 'widget', 'thing']),
    ('fulltext-keyword', PROJECT, ['search', 'gizmo']),
    ('fulltext-type', PROJECT, ['search', 'widget', '--type', 'project']),
    ('fulltext-type-json', PROJECT, ['search', 'widget', '-t', 'project', '-f', 'json']),
    ('fulltext-type-uppercase', PROJECT, ['search', 'widget', '--type', 'Project']),
    ('control-codes', PROJECT, ['search', 'codes'], NARROW),
    ('tags', PROJECT, ['search', 'tagged']),
    ('control-codes-json', PROJECT, ['search', 'codes', '--format=json']),
    ('fulltext-nothing', PROJECT, ['search', 'nothing-matches-this']),
    ('fulltext-nothing-json', PROJECT, ['search', 'nothing-matches-this', '--format', 'json']),
    ('fulltext-regex', PROJECT, ['search', 'wid.et']),
    ('fulltext-abandoned', PROJECT, ['search', 'old']),
    ('fulltext-branch-alias', PROJECT, ['search', 'branch']),
    ('fulltext-number-keyword', PROJECT, ['search', '424242']),
    ('fulltext-abandoned-values', PROJECT, ['search', 'abandoned-values']),
    ('fulltext-abandoned-values-json', PROJECT, ['search', 'abandoned-values', '--format=json']),
    # Names only: the package names of each list (or of `available-packages`); the name, `preg_quote`d.
    ('name', PROJECT, ['search', '--only-name', 'widget']),
    ('name-json', PROJECT, ['search', '-N', 'widget', '-f', 'json']),
    ('name-quoted', PROJECT, ['search', '-N', 'wid.et']),
    ('name-words', PROJECT, ['search', '-N', 'gadget', 'tool']),
    # Vendors only.
    ('vendor', PROJECT, ['search', '--only-vendor', 'a']),
    ('vendor-json', PROJECT, ['search', '-O', 'beta', '--format=json']),
    # A repository's `only` and `exclude`; vendors against them, as Composer checks them.
    ('only', ONLY, ['search', '-N', 'widget', 'whatever']),
    ('only-vendor', ONLY, ['search', '-O', 'delta']),
    ('exclude', EXCLUDE, ['search', '-N', 'widget', 'whatever']),
    # Repositories without a list or names: their own packages aren't searched.
    ('unlisted', UNLISTED, ['search', '-N', 'widget']),
    ('unlisted-vendor', UNLISTED, ['search', '-O', 'theta']),
    # A full-text query like `^vendor/name` without a search API: the list filters itself.
    ('caret', PROJECT, ['search', '^delta/w']),
    ('caret-star', PROJECT, ['search', '^delta/wh*']),
    # A search API the server doesn't answer; a full-text query no list can take as a pattern.
    ('search-api-missing', BROKEN, ['search', 'widget']),
    ('regex-invalid', PROJECT, ['search', 'wid(']),
    ('search-api-error-json', JSON_ERROR, ['search', 'widget']),
    ('search-api-forbidden', JSON_SHORT, ['search', 'widget']),
    ('search-api-unauthorized', LOCKED, ['search', 'widget']),
    # The warnings a repository's answers carry, each set once per host.
    ('warnings', WARNED, ['search', 'widget']),
    ('warnings-lists', WARNED, ['search', '-N', 'widget']),
    # A name past the terminal's width: PHP's `substr` with a negative length.
    ('name-past-width', PROJECT, ['search', 'longname'], NARROW),
    # A vcs repository: every version it reads.
    ('vcs', VCS, ['search', 'omega'], None, None, ['vcs/omega-widget']),
    # The platform's `composer` packages, which every system has.
    ('platform', PROJECT, ['search', '-N', 'composer-']),
    # Long descriptions cut to the terminal's width (at least 80).
    ('long', PROJECT, ['search', 'long'], NARROW),
    ('long-wide', PROJECT, ['search', 'long'], {'COLUMNS': '120'}),
    # Without a project, or with one Composer refuses: the global config's repositories.
    ('no-project', {}, ['search', 'widget'], None, GLOBAL),
    ('refused-project', {'composer.json': j({'name': 5})}, ['search', '-N', 'widget'], None, GLOBAL),
    # Errors.
    ('no-tokens', PROJECT, ['search']),
    ('format-unsupported', PROJECT, ['search', 'widget', '--format=xml']),
    ('name-and-vendor', PROJECT, ['search', '-N', '-O', 'widget']),
    ('format-before-modes', PROJECT, ['search', '-N', '-O', 'widget', '-f', 'xml']),
    ('json-syntax', {'composer.json': '{\n'}, ['search', 'widget']),
]


def serve():
    class Handler(http.server.BaseHTTPRequestHandler):
        protocol_version = 'HTTP/1.1'

        def log_message(self, *a):
            pass

        def do_GET(self):
            url = urllib.parse.urlsplit(self.path)
            params = {k: v[0] for k, v in urllib.parse.parse_qs(url.query, keep_blank_values=True).items()}
            if url.path in ERRORS:
                status, text = ERRORS[url.path]
                data = text.encode()
                self.send_response(status)
                self.send_header('Content-Type', 'application/json')
                self.send_header('Content-Length', str(len(data)))
                self.end_headers()
                self.wfile.write(data)
                return
            key = (url.path, params.get('q', ''), params.get('type', ''))
            if key in BODIES:
                body = BODIES[key]
            elif url.path == '/search.json':
                body = {'results': SEARCH.get((params.get('q', ''), params.get('type', '')), [])}
            elif url.path.endswith('/list.json') and url.query:
                names = SERVED[url.path]['packageNames']
                body = {'packageNames': [n for n in names if fnmatchcase(n.lower(), params.get('filter', '*').lower())]}
            elif url.query == '' and url.path in SERVED:
                body = SERVED[url.path]
            else:
                body = None
            data = json.dumps(body).encode() if body is not None else b''
            self.send_response(200 if body is not None else 404)
            # A 404 without JSON, whose body Composer leaves out of its error.
            self.send_header('Content-Type', 'application/json' if body is not None else 'text/plain')
            self.send_header('Content-Length', str(len(data)))
            self.end_headers()
            self.wfile.write(data)

    server = http.server.ThreadingHTTPServer(('127.0.0.1', 0), Handler)
    threading.Thread(target=server.serve_forever, daemon=True).start()
    return server


def exception_message(stderr):
    """The lines of Composer's exception block, without the command's usage, or of Symfony's own error."""
    lines = stderr.splitlines()
    start = next((i for i, l in enumerate(lines) if re.match(r'^In \S+ line \d+:$', l)), None)
    if start is None:
        if re.search(r'\n\nsearch \[', stderr):
            return [l.strip() for l in stderr.split('\n\n')[0].splitlines() if l.strip()]
        return None
    message = []
    for line in lines[start + 1:]:
        if line.startswith('search [') or line.startswith('Exception trace:'):
            break
        text = line[2:].rstrip() if line.startswith('  ') else line.rstrip()
        if text and not re.match(r'^In \S+ line \d+:$', text):
            message.append(text)
    return message


GIT_ENV = {'GIT_AUTHOR_NAME': 'a', 'GIT_AUTHOR_EMAIL': 'a@example.com', 'GIT_COMMITTER_NAME': 'a',
           'GIT_COMMITTER_EMAIL': 'a@example.com', 'GIT_AUTHOR_DATE': '2026-01-01T00:00:00Z',
           'GIT_COMMITTER_DATE': '2026-01-01T00:00:00Z', 'GIT_CONFIG_GLOBAL': '/dev/null', 'GIT_CONFIG_NOSYSTEM': '1'}


def make_git(directory):
    for args in (['init', '-q', '-b', 'main'], ['add', '-A'], ['commit', '-q', '-m', 'first'], ['tag', '1.0.0']):
        subprocess.run(['git', *args], cwd=directory, env={'PATH': os.environ['PATH'], **GIT_ENV}, check=True)


def record(url, name, files, args, extra_env=None, home_files=None, git=()):
    home = tempfile.mkdtemp(prefix='pun-search-home-')
    work = tempfile.mkdtemp(prefix='pun-search-')
    composer_home = os.path.join(home, '.composer')
    try:
        default_home = {'config.json': j({'repositories': [{'packagist.org': False}]})}
        for base, contents in ((work, files), (composer_home, default_home if home_files is None else home_files)):
            for path, content in contents.items():
                file = os.path.join(base, path)
                os.makedirs(os.path.dirname(file), exist_ok=True)
                with open(file, 'w') as f:
                    f.write(content.replace('{url}', url).replace('{dir}', os.path.realpath(work)))
        for directory in git:
            make_git(os.path.join(work, directory))
        env = {'PATH': os.environ['PATH'], 'HOME': home, 'COMPOSER_HOME': composer_home,
               'COMPOSER_CACHE_DIR': os.path.join(home, '.cache'), 'COMPOSER_ROOT_VERSION': '1.0.0', 'COLUMNS': '500',
               **(extra_env or {})}
        r = subprocess.run([shutil.which('php'), PHAR, '--no-interaction', *args], cwd=work, env=env,
                           capture_output=True, text=True, stdin=subprocess.DEVNULL, timeout=120)
        placeholders = lambda text: (text.replace(url, '{url}').replace(os.path.realpath(work), '{dir}')
                                     .replace(work, '{dir}'))
        case = {'name': name, 'files': files, 'home_files': home_files, 'env': extra_env or {}, 'git': list(git), 'args': args,
                'exit': r.returncode, 'stdout': placeholders(r.stdout), 'stderr': placeholders(r.stderr)}
        message = exception_message(case['stderr'])
        if message is not None and r.returncode != 0:
            case['message'] = message
            case['stderr'] = ''
        return case
    finally:
        shutil.rmtree(home)
        shutil.rmtree(work)


def main():
    version = subprocess.run(['php', PHAR, '--version'], capture_output=True, text=True).stdout
    assert 'Composer version 2.11.2 ' in version, version
    server = serve()
    url = f'http://127.0.0.1:{server.server_address[1]}'
    cases = [record(url, *c) for c in CASES]
    served = {'files': SERVED,
              'search': [{'path': '/search.json', 'q': q, 'type': t, 'body': {'results': r}} for (q, t), r in SEARCH.items()]
              + [{'path': p, 'q': q, 'type': t, 'body': b} for (p, q, t), b in BODIES.items()],
              'errors': [{'path': p, 'status': s, 'body': b} for p, (s, b) in ERRORS.items()]}
    with open(OUT, 'w') as f:
        json.dump({'served': served, 'cases': cases}, f, indent=1, ensure_ascii=False)
        f.write('\n')
    print(f'{OUT}: {len(cases)} cases')


if __name__ == '__main__':
    main()
