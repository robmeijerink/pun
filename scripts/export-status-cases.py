#!/usr/bin/env python3
"""Records `composer status` on small projects into crates/pun-cli/tests/fixtures/status.json.

Each case is one project: two packages installed from zip archives (which a local server serves, as the test does),
a metapackage, a path package linked into vendor/, and, in the git cases, a package installed from a git source.
`vendor/` is built as Composer installs it (the archives extracted, installed.json written), then the case's steps
edit it. Composer 2.11.2 (`composer` on the PATH, else .oracle/composer) runs `status` and `status -v` on each; the
fixture keeps the exit codes and what the output lists: the packages with local changes (and, with -v, their changed
files), with unpushed changes, and with version variations (with -v, the versions).

Run: scripts/export-status-cases.py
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
import sys
import tempfile
import threading
import zipfile

ROOT = os.path.dirname(os.path.dirname(os.path.abspath(__file__)))
OUT = os.path.join(ROOT, "crates/pun-cli/tests/fixtures/status.json")

# Each archive's files, under the wrapper directory zips from GitHub have.
ARCHIVES = {
    "acme/a": {"src/A.php": "<?php\nclass A {}\n", "README.md": "# A\n", "empty.txt": "", "bin/tool": "#!/bin/sh\necho a\n"},
    "acme/b": {"src/B.php": "<?php\nclass B {}\n", "src/Sub/C.php": "<?php\nclass C {}\n"},
}

GIT_ENV = {"GIT_AUTHOR_NAME": "A", "GIT_AUTHOR_EMAIL": "a@example.com", "GIT_COMMITTER_NAME": "A",
           "GIT_COMMITTER_EMAIL": "a@example.com", "GIT_AUTHOR_DATE": "2025-01-01T00:00:00Z",
           "GIT_COMMITTER_DATE": "2025-01-01T00:00:00Z", "GIT_CONFIG_GLOBAL": "/dev/null", "GIT_CONFIG_NOSYSTEM": "1"}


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
    p = {"name": name, "version": "1.0.0", "version_normalized": "1.0.0.0", "type": "library",
         "dist": {"type": "zip", "url": f"http://127.0.0.1:{port}/dist/{short}.zip", "reference": f"ref-{short}",
                  "shasum": hashlib.sha1(ZIPS[name]).hexdigest()},
         "installation-source": "dist", "install-path": f"../{name}"}
    p.update(extra)
    return p


def packages(port, git):
    out = [
        package("acme/a", port, bin=["bin/tool"]),
        package("acme/b", port),
        {"name": "acme/meta", "version": "1.0.0", "version_normalized": "1.0.0.0", "type": "metapackage",
         "installation-source": "dist", "install-path": None},
        {"name": "acme/p", "version": "dev-main", "version_normalized": "dev-main", "type": "library",
         "dist": {"type": "path", "url": "packages/p", "reference": "abc"}, "installation-source": "dist",
         "install-path": "../acme/p", "transport-options": {"relative": True}},
    ]
    if git:
        out.append({"name": "acme/g", "version": "1.0.0", "version_normalized": "1.0.0.0", "type": "library",
                    "source": {"type": "git", "url": "https://example.com/acme/g.git", "reference": "{HEAD}"},
                    "installation-source": "source", "install-path": "../acme/g"})
    return out


# The steps that edit vendor/ after it is built, by case.
CASES = {
    "clean": [],
    "changed": [{"write": "vendor/acme/a/src/A.php", "content": "<?php\nclass A { }\n"}],
    "removed": [{"delete": "vendor/acme/b/src/Sub/C.php"}],
    "added": [{"write": "vendor/acme/a/src/New.php", "content": "<?php\n"}],
    "emptied": [{"write": "vendor/acme/a/README.md", "content": ""}],
    "empty-added": [{"write": "vendor/acme/b/blank.txt", "content": ""}],
    "same-content": [{"write": "vendor/acme/a/src/A.php", "content": "<?php\nclass A {}\n"}],
    "symlink-in-package": [{"delete": "vendor/acme/b/src/B.php"}, {"symlink": "vendor/acme/b/src/B.php", "target": "Sub/C.php"}],
    "two-packages": [{"write": "vendor/acme/a/src/A.php", "content": "x"}, {"delete": "vendor/acme/b/src/B.php"},
                     {"write": "vendor/acme/b/src/D.php", "content": "<?php\n"}],
    "path-symlink": [{"link-path": True}],
    "git-clean": [{"git": True}],
    "git-local": [{"git": True}, {"write": "vendor/acme/g/src/G.php", "content": "<?php\nclass G { }\n"}],
    "git-untracked": [{"git": True}, {"write": "vendor/acme/g/new.txt", "content": "new\n"}],
    "git-version": [{"git": True}, {"git-commit": "second"}],
    "git-all": [{"git": True, "remote": True}, {"git-commit": "second"},
                {"write": "vendor/acme/g/src/G.php", "content": "<?php\n"}, {"write": "vendor/acme/a/src/A.php", "content": "x"}],
    "git-pushed": [{"git": True, "remote": True}],
}


def git(cwd, *args):
    subprocess.run(["git", *args], cwd=cwd, env={**os.environ, **GIT_ENV}, check=True, capture_output=True)


def head(cwd):
    return subprocess.run(["git", "rev-parse", "HEAD"], cwd=cwd, env={**os.environ, **GIT_ENV}, check=True,
                          capture_output=True, text=True).stdout.strip()


def build(d, port, steps):
    """The project in `d`: composer.json, vendor/ as Composer installs it, then the case's steps."""
    git_case = any("git" in s for s in steps)
    with open(os.path.join(d, "composer.json"), "w") as f:
        json.dump({"name": "acme/app", "version": "1.0.0", "require": {"acme/a": "*", "acme/b": "*"},
                   "repositories": [{"packagist.org": False}], "config": {"secure-http": False}}, f)
    for name, files in ARCHIVES.items():
        for path, content in files.items():
            full = os.path.join(d, "vendor", name, path)
            os.makedirs(os.path.dirname(full), exist_ok=True)
            with open(full, "w") as f:
                f.write(content)
            if path.startswith("bin/"):
                os.chmod(full, 0o755)
    os.makedirs(os.path.join(d, "packages/p"), exist_ok=True)
    with open(os.path.join(d, "packages/p/composer.json"), "w") as f:
        json.dump({"name": "acme/p"}, f)
    # A path package copied into vendor/ unless a step links it.
    shutil.copytree(os.path.join(d, "packages/p"), os.path.join(d, "vendor/acme/p"))
    refs = {}
    for step in steps:
        target = os.path.join(d, step.get("write") or step.get("delete") or step.get("symlink") or ".")
        if "write" in step:
            os.makedirs(os.path.dirname(target), exist_ok=True)
            with open(target, "w") as f:
                f.write(step["content"])
        elif "delete" in step:
            os.remove(target)
        elif "symlink" in step:
            os.symlink(step["target"], target)
        elif "link-path" in step:
            shutil.rmtree(os.path.join(d, "vendor/acme/p"))
            os.symlink("../../packages/p", os.path.join(d, "vendor/acme/p"))
        elif step.get("git"):
            g = os.path.join(d, "vendor/acme/g")
            os.makedirs(os.path.join(g, "src"))
            with open(os.path.join(g, "src/G.php"), "w") as f:
                f.write("<?php\nclass G {}\n")
            git(g, "init", "-q", "-b", "main")
            git(g, "add", "-A")
            git(g, "commit", "-q", "-m", "first")
            refs["HEAD"] = head(g)
            if step.get("remote"):
                remote = os.path.join(d, "remote.git")
                git(d, "init", "-q", "--bare", remote)
                git(g, "remote", "add", "origin", remote)
                git(g, "push", "-q", "origin", "main")
                git(g, "fetch", "-q", "--all")
        elif "git-commit" in step:
            g = os.path.join(d, "vendor/acme/g")
            with open(os.path.join(g, "src/G2.php"), "w") as f:
                f.write(step["git-commit"])
            git(g, "add", "-A")
            git(g, "commit", "-q", "-m", step["git-commit"])
    installed = json.loads(json.dumps(packages(port, git_case)).replace("{HEAD}", refs.get("HEAD", "")))
    os.makedirs(os.path.join(d, "vendor/composer"), exist_ok=True)
    with open(os.path.join(d, "vendor/composer/installed.json"), "w") as f:
        json.dump({"packages": installed, "dev": True, "dev-package-names": []}, f)


def parse(text, d):
    """What `composer status` lists: each section's paths (relative to the project), and with -v their lines."""
    text = text.replace(os.path.realpath(d) + "/", "").replace(d + "/", "")
    sections = {"changes": {}, "unpushed": {}, "versions": {}}
    current, path = None, None
    for line in text.splitlines():
        if line.startswith("You have changes in"):
            current = "changes"
        elif line.startswith("You have unpushed changes"):
            current = "unpushed"
        elif line.startswith("You have version variations"):
            current = "versions"
        elif line.startswith(("No local changes", "Use --verbose")) or current is None or not line.strip():
            continue
        elif line.startswith("    "):
            sections[current][path].append(line.strip())
        else:
            path = line.rstrip(":")
            sections[current][path] = []
    for section in sections.values():
        for k in section:
            section[k] = sorted(section[k])
    return sections


def serve():
    class Handler(http.server.BaseHTTPRequestHandler):
        def log_message(self, *a):
            pass

        def do_GET(self):
            name = "acme/" + self.path.rsplit("/", 1)[-1].removesuffix(".zip")
            body = ZIPS.get(name)
            self.send_response(200 if body else 404)
            self.send_header("Content-Length", str(len(body or b"")))
            self.end_headers()
            self.wfile.write(body or b"")

    server = http.server.ThreadingHTTPServer(("127.0.0.1", 0), Handler)
    threading.Thread(target=server.serve_forever, daemon=True).start()
    return server


def main():
    composer = shutil.which("composer") or os.path.join(ROOT, ".oracle/composer")
    server = serve()
    port = server.server_address[1]
    out = {"archives": ARCHIVES, "zips": {k: base64.b64encode(v).decode() for k, v in ZIPS.items()},
           "installed": json.loads(json.dumps(packages("{port}", True))), "cases": []}
    for name, steps in CASES.items():
        result = {}
        for args in ([], ["-v"]):
            with tempfile.TemporaryDirectory() as d:
                build(d, port, steps)
                env = {**os.environ, **GIT_ENV, "COMPOSER_CACHE_DIR": os.path.join(d, ".cache"),
                       "COMPOSER_HOME": os.path.join(d, ".home"), "COMPOSER_NO_INTERACTION": "1"}
                run = subprocess.run([composer, "status", "--no-plugins", *args], cwd=d, env=env,
                                     stdout=subprocess.PIPE, stderr=subprocess.STDOUT, text=True)
                lines = "\n".join(l for l in run.stdout.splitlines() if not l.startswith("Warning: Accessing"))
                result["verbose" if args else "plain"] = {"exit": run.returncode, "lists": parse(lines, d)}
        print(name, json.dumps(result), file=sys.stderr)
        out["cases"].append({"name": name, "steps": steps, "composer": result})
    server.shutdown()
    with open(OUT, "w") as f:
        json.dump(out, f, indent=1, sort_keys=True)
        f.write("\n")


if __name__ == "__main__":
    main()
