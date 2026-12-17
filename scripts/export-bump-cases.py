#!/usr/bin/env python3
"""Records `composer bump` on small projects into crates/pun-cli/tests/fixtures/bump.json.

Each case is one project: a composer.json, and a composer.lock and vendor/composer/installed.json when the case has
them (with the packages' directories in vendor/ when the case says `dirs`: Composer leaves out an installed
package whose directory is missing), all written as the case says (the lock fresh unless the case says otherwise) (no package is downloaded: bump reads only the lock or installed.json). Composer
2.11.2 (`composer` on the PATH, else .oracle/composer) runs `bump` with the case's arguments. The fixture keeps the
exit code, whether Composer failed with an exception, the requirements a dry run lists, whether Composer warned
that the project is a library, and composer.json
and composer.lock (bytes and modification time kept or not) afterwards.

Run: scripts/export-bump-cases.py
"""

import copy
import json
import os
import re
import shutil
import subprocess
import tempfile

ROOT = os.path.dirname(os.path.dirname(os.path.abspath(__file__)))
OUT = os.path.join(ROOT, "crates/pun-cli/tests/fixtures/bump.json")


def pkg(name, version, **extra):
    p = {"name": name, "version": version, "type": "library",
         "dist": {"type": "zip", "url": f"https://example.com/{name}.zip", "reference": "abc", "shasum": ""}}
    p.update(extra)
    return p


PACKAGES = [
    pkg("acme/a", "1.2.3"),
    pkg("acme/c", "dev-main", extra={"branch-alias": {"dev-main": "3.1.x-dev"}}),
    pkg("acme/e", "1.4.0"),
    pkg("acme/f", "2.0.0"),
    pkg("acme/g", "v4.5.6"),
    pkg("acme/h", "dev-feature"),
]
PACKAGES_DEV = [pkg("acme/b", "2.4.0"), pkg("acme/d", "1.0.0")]

MANIFEST = {
    "name": "acme/app",
    "type": "project",
    "require": {"php": ">=8.1", "acme/a": "^1.0", "acme/c": "^3.0", "acme/e": "~1.0", "acme/f": ">=1.5 <3",
                "acme/g": "^4.0 || ^5.0", "acme/h": "dev-feature", "acme/missing": "^1.0"},
    "require-dev": {"acme/b": "2.*", "acme/d": "^1.0"},
}

# Each case: args, and how its project differs from the base one (a manifest, a lock or not, installed.json).
CASES = [
    {"name": "everything", "args": []},
    {"name": "dry run", "args": ["--dry-run"]},
    {"name": "dev only", "args": ["--dev-only"]},
    {"name": "dev only short", "args": ["-D"]},
    {"name": "no dev only", "args": ["--no-dev-only"]},
    {"name": "no dev only short, dry run", "args": ["-R", "--dry-run"]},
    {"name": "both scopes", "args": ["--dev-only", "--no-dev-only"]},
    {"name": "one package", "args": ["acme/a"]},
    {"name": "wildcard", "args": ["acme/[ab]*", "acme/*"]},
    {"name": "package with a constraint", "args": ["acme/a:^2", "acme/b=3", "acme/e 1"]},
    {"name": "uppercase filter", "args": ["ACME/E"]},
    {"name": "filter matching nothing", "args": ["nope/*"]},
    {"name": "library", "args": [], "manifest": {"type": "library"}},
    {"name": "library dev only", "args": ["--dev-only"], "manifest": {"type": "library"}},
    {"name": "no type", "args": ["--dry-run"], "manifest": {"type": None}},
    {"name": "already bumped", "args": [],
     "manifest": {"require": {"acme/a": "^1.2.3"}, "require-dev": {"acme/b": "^2.4"}}},
    {"name": "already bumped, dry run", "args": ["--dry-run"],
     "manifest": {"require": {"acme/a": "^1.2.3"}, "require-dev": {}}},
    {"name": "stale lock", "args": [], "fresh": False},
    {"name": "stale lock, dry run", "args": ["--dry-run"], "fresh": False},
    {"name": "lock disabled", "args": [], "manifest": {"config": {"lock": False}}},
    {"name": "lock disabled, no lock, installed", "args": [], "manifest": {"config": {"lock": False}},
     "lock": False, "installed": True},
    {"name": "lock disabled, nothing installed", "args": [], "manifest": {"config": {"lock": False}},
     "lock": False},
    {"name": "no lock", "args": [], "lock": False, "installed": "dirs"},
    {"name": "no lock, installed directories missing", "args": [], "lock": False, "installed": True},
    {"name": "tabs and odd layout", "args": [], "layout": "tabs"},
    {"name": "inline", "args": [], "layout": "inline"},
]


def manifest_for(case):
    m = copy.deepcopy(MANIFEST)
    for k, v in case.get("manifest", {}).items():
        if v is None:
            m.pop(k, None)
        else:
            m[k] = v
    return m


def layout(m, kind):
    if kind == "tabs":
        return json.dumps(m, indent="\t").replace('": ', '" :  ') + "\n"
    if kind == "inline":
        return json.dumps(m) + "\n"
    return json.dumps(m, indent=4) + "\n"


def composer():
    return shutil.which("composer") or os.path.join(ROOT, ".oracle/composer")


def content_hash(text, cwd, env):
    code = "Phar::loadPhar('" + composer() + "'); require 'phar://composer.phar/vendor/autoload.php'; " \
           "echo Composer\\Package\\Locker::getContentHash(file_get_contents('composer.json'));"
    return subprocess.run(["php", "-r", code], cwd=cwd, env=env, check=True, capture_output=True, text=True).stdout


def lock_text(hash_):
    lock = {"_readme": ["This file locks the dependencies of your project to a known state"],
            "content-hash": hash_, "packages": PACKAGES, "packages-dev": PACKAGES_DEV, "aliases": [],
            "minimum-stability": "stable", "stability-flags": {}, "prefer-stable": False, "prefer-lowest": False,
            "platform": {}, "platform-dev": {}, "plugin-api-version": "2.6.0"}
    return json.dumps(lock, indent=4) + "\n"


def run_case(case, home):
    with tempfile.TemporaryDirectory() as tmp:
        env = {"PATH": os.environ["PATH"], "HOME": home, "COMPOSER_HOME": os.path.join(home, "composer"),
               "COMPOSER_CACHE_DIR": os.path.join(home, "cache"), "COMPOSER_NO_INTERACTION": "1"}
        manifest = layout(manifest_for(case), case.get("layout"))
        with open(os.path.join(tmp, "composer.json"), "w") as f:
            f.write(manifest)
        lock = None
        if case.get("lock", True):
            lock = lock_text(content_hash(manifest, tmp, env) if case.get("fresh", True) else "0" * 32)
            with open(os.path.join(tmp, "composer.lock"), "w") as f:
                f.write(lock)
            os.utime(os.path.join(tmp, "composer.lock"), (1700000000, 1700000000))
        if case.get("installed"):
            os.makedirs(os.path.join(tmp, "vendor/composer"))
            installed = [dict(p, **{"install-path": "../" + p["name"]}) for p in PACKAGES + PACKAGES_DEV]
            with open(os.path.join(tmp, "vendor/composer/installed.json"), "w") as f:
                json.dump({"packages": installed, "dev": True, "dev-package-names": ["acme/b", "acme/d"]}, f)
            if case["installed"] == "dirs":
                for p in installed:
                    os.makedirs(os.path.join(tmp, "vendor", p["name"]))
        out = subprocess.run([composer(), "bump", *case["args"]], cwd=tmp, env=env, capture_output=True, text=True)
        text = out.stdout + out.stderr
        with open(os.path.join(tmp, "composer.json")) as f:
            manifest_after = f.read()
        lock_after, lock_mtime = None, None
        if lock is not None:
            with open(os.path.join(tmp, "composer.lock")) as f:
                lock_after = f.read()
            lock_mtime = os.path.getmtime(os.path.join(tmp, "composer.lock")) == 1700000000
        return {
            "name": case["name"], "args": case["args"], "manifest": manifest, "lock": lock,
             "installed": case.get("installed", False),
            "exit": out.returncode,
            "would": [list(m) for m in re.findall(r"^ - (require(?:-dev)?)\.(\S+): (.+)$", text, re.M)],
            "library": "not recommended for libraries" in text,
            # Composer failed with an exception (a run error, which Pun exits 2 for).
            "crashed": "Exception]" in text,
            "manifest_after": manifest_after,
            "lock_hash_after": json.loads(lock_after)["content-hash"] if lock_after else None,
            "lock_rest_unchanged": lock_after is None or
            re.sub(r'"content-hash": "\w+"', "", lock_after) == re.sub(r'"content-hash": "\w+"', "", lock),
            "lock_mtime_kept": lock_mtime,
        }


def main():
    with tempfile.TemporaryDirectory() as home:
        cases = [run_case(c, home) for c in CASES]
    fixture = {"packages": PACKAGES, "packages-dev": PACKAGES_DEV, "cases": cases}
    with open(OUT, "w") as f:
        json.dump(fixture, f, indent=2)
        f.write("\n")
    print(f"wrote {len(cases)} cases to {OUT}")


if __name__ == "__main__":
    main()
