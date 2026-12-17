#!/usr/bin/env python3
"""Records `composer reinstall` on small projects into crates/pun-cli/tests/fixtures/reinstall.json.

Each case is one project with a lock of four packages, which a local server serves as zip archives: acme/a and
acme/c (of type `acme-thing`) required, acme/b required for dev, and the metapackage acme/meta. Composer 2.11.2
(`composer` on the PATH, else .oracle/composer) installs it (with `--no-dev` when the case says so), the case's steps
edit vendor/, and `composer reinstall` runs with the case's arguments. The fixture keeps the exit code, the packages
Composer installed again in its order, the patterns it warned match nothing, whether it found nothing to reinstall,
and every file of the archived packages in vendor/ afterwards.

Run: scripts/export-reinstall-cases.py
"""

import base64
import hashlib
import http.server
import io
import json
import os
import re
import shutil
import subprocess
import tempfile
import threading
import zipfile

ROOT = os.path.dirname(os.path.dirname(os.path.abspath(__file__)))
OUT = os.path.join(ROOT, "crates/pun-cli/tests/fixtures/reinstall.json")

ARCHIVES = {
    "acme/a": {"src/A.php": "<?php\nclass A {}\n", "README.md": "# A\n", "bin/tool": "#!/bin/sh\necho a\n"},
    "acme/b": {"src/B.php": "<?php\nclass B {}\n", "src/Sub/C.php": "<?php\nclass C {}\n"},
    "acme/c": {"lib/C.php": "<?php\nclass CC {}\n"},
}

CASES = [
    {"name": "edited file restored", "args": ["acme/a"],
     "steps": [{"write": "vendor/acme/a/src/A.php", "content": "<?php\n// edited\n"}]},
    {"name": "deleted file restored, extra file removed", "args": ["acme/b"],
     "steps": [{"delete": "vendor/acme/b/src/B.php"}, {"write": "vendor/acme/b/extra.txt", "content": "x\n"}]},
    {"name": "untouched package left alone", "args": ["acme/a"],
     "steps": [{"write": "vendor/acme/b/src/B.php", "content": "<?php\n// edited\n"}]},
    {"name": "wildcard", "args": ["acme/*"],
     "steps": [{"write": "vendor/acme/c/lib/C.php", "content": "x"}, {"delete": "vendor/acme/a/README.md"}]},
    {"name": "wildcard in the middle, case-insensitive", "args": ["ACME/*a"], "steps": []},
    {"name": "type", "args": ["--type", "acme-thing"],
     "steps": [{"write": "vendor/acme/c/lib/C.php", "content": "x"}]},
    {"name": "two types", "args": ["--type", "library", "--type", "metapackage"],
     "steps": [{"write": "vendor/acme/a/src/A.php", "content": "x"}]},
    {"name": "type matching nothing", "args": ["--type", "project"], "steps": []},
    {"name": "pattern matching nothing", "args": ["nope/x"], "steps": []},
    {"name": "one pattern of two matching", "args": ["nope/*", "acme/c"],
     "steps": [{"write": "vendor/acme/c/lib/C.php", "content": "x"}]},
    {"name": "same package twice", "args": ["acme/a", "acme/*a"], "steps": []},
    {"name": "dev package after --no-dev", "args": ["acme/b"], "no_dev": True, "steps": []},
    {"name": "no-dev install keeps no-dev", "args": ["acme/*"], "no_dev": True,
     "steps": [{"write": "vendor/acme/a/src/A.php", "content": "x"}]},
    {"name": "no autoloader", "args": ["acme/a", "--no-autoloader", "--no-scripts", "--no-plugins", "--no-progress"],
     "steps": [{"write": "vendor/acme/a/src/A.php", "content": "x"}]},
    {"name": "optimized autoloader", "args": ["acme/a", "-o", "--prefer-dist"], "steps": []},
    {"name": "no arguments", "args": [], "steps": []},
    {"name": "names and type", "args": ["acme/a", "--type", "library"], "steps": []},
]


def zip_bytes(name):
    buf = io.BytesIO()
    with zipfile.ZipFile(buf, "w") as z:
        for path, content in sorted(ARCHIVES[name].items()):
            info = zipfile.ZipInfo(f"acme-{name.split('/')[1]}-1234567/{path}", date_time=(2025, 1, 1, 0, 0, 0))
            info.external_attr = (0o755 if path.startswith("bin/") else 0o644) << 16
            z.writestr(info, content)
    return buf.getvalue()


ZIPS = {name: zip_bytes(name) for name in ARCHIVES}


def package(name, port, **extra):
    short = name.split("/")[1]
    p = {"name": name, "version": "1.0.0", "type": "library",
         "dist": {"type": "zip", "url": f"http://127.0.0.1:{port}/dist/{short}.zip", "reference": f"ref-{short}",
                  "shasum": hashlib.sha1(ZIPS[name]).hexdigest()},
         "autoload": {"classmap": [next(iter(ARCHIVES[name])).split("/")[0] + "/"]}}
    p.update(extra)
    return p


def lock(port):
    return {
        "content-hash": "0123456789abcdef0123456789abcdef",
        "packages": [
            package("acme/a", port, bin=["bin/tool"]),
            package("acme/c", port, type="acme-thing"),
            {"name": "acme/meta", "version": "1.0.0", "type": "metapackage"},
        ],
        "packages-dev": [package("acme/b", port)],
        "aliases": [], "minimum-stability": "stable", "stability-flags": {}, "prefer-stable": False,
        "prefer-lowest": False, "platform": {}, "platform-dev": {}, "plugin-api-version": "2.6.0",
    }


MANIFEST = {"name": "acme/app", "require": {"acme/a": "*", "acme/c": "*", "acme/meta": "*"},
            "require-dev": {"acme/b": "*"}, "repositories": [{"packagist.org": False}],
            "config": {"secure-http": False}}


class Handler(http.server.BaseHTTPRequestHandler):
    def do_GET(self):
        body = ZIPS.get("acme/" + self.path.rsplit("/", 1)[-1].removesuffix(".zip"))
        self.send_response(200 if body else 404)
        self.send_header("Content-Length", str(len(body or b"")))
        self.end_headers()
        self.wfile.write(body or b"")

    def log_message(self, *args):
        pass


def composer():
    return shutil.which("composer") or os.path.join(ROOT, ".oracle/composer")


def files(vendor):
    out = {}
    for name in ARCHIVES:
        base = os.path.join(vendor, name)
        for dirpath, _, names in os.walk(base):
            for f in names:
                path = os.path.join(dirpath, f)
                with open(path, encoding="utf-8") as fh:
                    out[os.path.relpath(path, vendor)] = fh.read()
    return dict(sorted(out.items()))


def classes(path):
    """The classes of a written autoload_classmap.php, None when there is none."""
    if not os.path.exists(path):
        return None
    with open(path) as f:
        return sorted(re.findall(r"^\s*'([^']+)' =>", f.read(), re.M))


def run_case(case, port, home):
    with tempfile.TemporaryDirectory() as tmp:
        with open(os.path.join(tmp, "composer.json"), "w") as f:
            json.dump(MANIFEST, f)
        with open(os.path.join(tmp, "composer.lock"), "w") as f:
            json.dump(lock(port), f)
        env = {"PATH": os.environ["PATH"], "HOME": home, "COMPOSER_HOME": os.path.join(home, "composer"),
               "COMPOSER_CACHE_DIR": os.path.join(home, "cache"), "COMPOSER_NO_INTERACTION": "1",
               "COMPOSER_NO_AUDIT": "1"}
        install = [composer(), "install", "--no-progress"] + (["--no-dev"] if case.get("no_dev") else [])
        subprocess.run(install, cwd=tmp, env=env, check=True, capture_output=True)
        for step in case["steps"]:
            if "write" in step:
                path = os.path.join(tmp, step["write"])
                os.makedirs(os.path.dirname(path), exist_ok=True)
                with open(path, "w") as f:
                    f.write(step["content"])
            else:
                os.remove(os.path.join(tmp, step["delete"]))
        # Whether the reinstall writes the autoloader shows in this file coming back.
        os.remove(os.path.join(tmp, "vendor/composer/autoload_classmap.php"))
        out = subprocess.run([composer(), "reinstall", *case["args"]], cwd=tmp, env=env, capture_output=True,
                             text=True)
        err = out.stderr
        return {
            "name": case["name"], "args": case["args"], "no_dev": case.get("no_dev", False),
            "steps": case["steps"], "exit": out.returncode,
            "reinstalled": re.findall(r"- Installing (\S+) \(", err),
            "unmatched": re.findall(r'Pattern "([^"]*)" does not match', err),
            "nothing": "Found no packages to reinstall" in err,
            "classes": classes(os.path.join(tmp, "vendor/composer/autoload_classmap.php")),
            "files": files(os.path.join(tmp, "vendor")) if os.path.isdir(os.path.join(tmp, "vendor/acme")) else {},
        }


def main():
    server = http.server.ThreadingHTTPServer(("127.0.0.1", 0), Handler)
    threading.Thread(target=server.serve_forever, daemon=True).start()
    port = server.server_address[1]
    with tempfile.TemporaryDirectory() as home:
        cases = [run_case(c, port, home) for c in CASES]
    server.shutdown()
    fixture = {"manifest": MANIFEST, "lock": json.loads(json.dumps(lock(port)).replace(str(port), "{port}")),
               "archives": ARCHIVES, "zips": {k: base64.b64encode(v).decode() for k, v in ZIPS.items()},
               "cases": cases}
    with open(OUT, "w") as f:
        json.dump(fixture, f, indent=2)
        f.write("\n")
    print(f"wrote {len(cases)} cases to {OUT}")


if __name__ == "__main__":
    main()
