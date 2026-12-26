#!/usr/bin/env python3
"""Records `composer audit`'s result on small projects into crates/pun-cli/tests/fixtures/audit.json.

Each case is a project (composer.json, and composer.lock and vendor/composer/installed.json when it has them) that
reads one local Composer repository: a packages.json with a security-advisories API and a malware filter list, the
per-package files, and the advisories the API knows. No case reaches Packagist. Composer 2.11.2 (`composer` on the
PATH, else .oracle/composer) runs each case with `--format=json`; the fixture keeps its exit code and the data of its
JSON report (or the error line when it stops), which the test compares with Pun's.

Run: scripts/export-audit-cases.py
"""

import http.server
import json
import os
import subprocess
import sys
import tempfile
import threading
import urllib.parse

ROOT = os.path.dirname(os.path.dirname(os.path.abspath(__file__)))
OUT = os.path.join(ROOT, "crates/pun-cli/tests/fixtures/audit.json")


def advisory(pid, name, affected, severity, cve=None, title=None, remote=None):
    return {
        "advisoryId": pid,
        "packageName": name,
        "remoteId": remote or f"GHSA-{pid[5:]}",
        "title": title or f"Flaw {pid} in {name}",
        "link": f"https://example.com/{pid}",
        "cve": cve,
        "affectedVersions": affected,
        "source": "GitHub",
        "reportedAt": "2025-03-04 05:06:07",
        "composerRepository": "https://packagist.org",
        "severity": severity,
        "sources": [{"name": "GitHub", "remoteId": remote or f"GHSA-{pid[5:]}"}],
    }


# What the repository's API knows, by package name.
ADVISORIES = {
    "acme/web": [
        advisory("PKSA-aaaa-0001", "acme/web", ">=1.0,<1.5", "high", "CVE-2025-0001"),
        advisory("PKSA-aaaa-0002", "acme/web", "<1.2", "low"),
        advisory("PKSA-aaaa-0003", "acme/web", ">=2.0,<2.1", "critical"),
    ],
    "acme/log": [advisory("PKSA-bbbb-0001", "acme/log", "<3.0", "medium", remote="GHSA-remote-log")],
    "acme/test": [advisory("PKSA-cccc-0001", "acme/test", "<9", "critical", "CVE-2025-0009")],
    "acme/util": [advisory("PKSA-dddd-0001", "acme/util", ">=5", "high")],
    "acme/legacy": [advisory("PKSA-eeee-0001", "acme/legacy", "^0.9", "medium")],
}

# The malware list's entries, in the per-package files.
FILTER = {
    "acme/evil": {"malware": [{"package": "acme/evil", "constraint": "1.0.0", "reason": "steals keys", "url": "https://example.com/evil", "id": "MAL-1", "source": "aikido"}]},
}


def package(name, version, **extra):
    p = {"name": name, "version": version, "version_normalized": normalize(version), "type": "library",
         "dist": {"type": "zip", "url": f"https://example.com/{name}.zip", "reference": "abc"}}
    p.update(extra)
    return p


def normalize(v):
    if v.startswith("dev-"):
        return v
    parts = v.lstrip("v").split(".")
    while len(parts) < 4:
        parts.append("0")
    return ".".join(parts)


LOCK_PACKAGES = [
    package("acme/web", "1.1.0", require={"acme/log": "^2.0", "acme/util": "^4.0"}),
    package("acme/log", "2.5.0"),
    package("acme/util", "4.0.0"),
    package("acme/old", "1.0.0", abandoned="acme/new"),
    package("acme/gone", "2.0.0", abandoned=True),
    package("acme/evil", "1.0.0"),
    package("acme/bundle", "1.0.0", replace={"acme/legacy": "0.9.5"}),
]
LOCK_DEV = [
    package("acme/test", "8.0.0"),
    package("acme/dev-only", "dev-main", require={"acme/test": "*"}),
]


def manifest(port, require=None, require_dev=None, config=None, repos=None):
    m = {
        "name": "acme/app",
        "version": "1.0.0",
        "require": require if require is not None else {"php": ">=8.0", "acme/web": "^1.0", "acme/old": "*", "acme/gone": "*", "acme/evil": "*", "acme/bundle": "*"},
        "require-dev": require_dev if require_dev is not None else {"acme/dev-only": "dev-main"},
        "repositories": repos if repos is not None else [{"type": "composer", "url": f"http://127.0.0.1:{port}"}, {"packagist.org": False}],
        "config": {"secure-http": False, **(config or {})},
    }
    return m


def lock(packages, dev):
    return {"content-hash": "0" * 32, "packages": packages, "packages-dev": dev, "aliases": [],
            "minimum-stability": "stable", "stability-flags": {}, "prefer-stable": False, "prefer-lowest": False,
            "platform": {}, "platform-dev": {}, "plugin-api-version": "2.6.0"}


def installed(packages, dev):
    names = [p["name"] for p in dev]
    out = []
    for p in packages + dev:
        q = dict(p)
        q["install-path"] = f"../{p['name']}"
        out.append(q)
    return {"packages": out, "dev": True, "dev-package-names": names}


def cases(port):
    full = lock(LOCK_PACKAGES, LOCK_DEV)
    inst = installed(LOCK_PACKAGES, LOCK_DEV)
    base = {"composer.json": manifest(port), "composer.lock": full, "vendor/composer/installed.json": inst}

    def case(name, args=(), env=None, missing=(), **files):
        f = dict(base)
        for k, v in files.items():
            k = {"manifest": "composer.json", "lockfile": "composer.lock", "inst": "vendor/composer/installed.json"}[k]
            if v is None:
                f.pop(k, None)
            else:
                f[k] = v
        return {"name": name, "args": list(args), "env": env or {}, "files": f, "missing": list(missing)}

    only_web = installed(LOCK_PACKAGES[:3], [])
    # The cooldown cases: dates long past with a cooldown of a century, so they stay in it (`availableIn`, which
    # counts from now, is left out of the summary).
    dated = [
        dict(LOCK_PACKAGES[0], time="2026-12-20T10:00:00+00:00"),
        dict(LOCK_PACKAGES[1], time="1900-01-01T00:00:00+00:00", **{"published-time": "2026-12-21 10:00:00"}),
        dict(LOCK_PACKAGES[2], time="1797000000"),
        dict(LOCK_PACKAGES[3], time="2026-12-19T08:00:00+02:00"),
        dict(LOCK_PACKAGES[4], time="1900-06-01T00:00:00+00:00"),
        LOCK_PACKAGES[5], LOCK_PACKAGES[6],
    ]
    dated_dev = [dict(LOCK_DEV[0], time="2026-12-22T00:00:00+00:00"), dict(LOCK_DEV[1], time="2026-12-22T00:00:00+00:00")]
    century = {"period": "36500 days"}
    cool = lambda **c: manifest(port, config={"policy": {"cooldown": {**century, **c}}})
    util_only = dict(manifest=manifest(port, require={"acme/util": "*"}, require_dev={}),
                     lockfile=lock([dated[2]], []), inst=installed([dated[2]], []))
    return [
        case("installed"),
        case("no-dev", ["--no-dev"]),
        # The environment turns --no-dev on, as `BaseCommand::initialize` does.
        case("no-dev-env", [], env={"COMPOSER_NO_DEV": "1"}),
        case("locked", ["--locked"]),
        case("locked-no-dev", ["--locked", "--no-dev"]),
        case("direct", ["--direct"]),
        case("direct-no-dev", ["-D", "--no-dev"]),
        case("abandoned-ignore", ["--abandoned=ignore"]),
        case("abandoned-report", ["--abandoned", "report"]),
        case("abandoned-env", env={"COMPOSER_AUDIT_ABANDONED": "report"}),
        case("abandoned-env-bad", env={"COMPOSER_AUDIT_ABANDONED": "nope"}),
        case("abandoned-bad", ["--abandoned=nope"]),
        case("ignore-severity", ["--ignore-severity=high", "--ignore-severity", "critical"]),
        case("config-ignore", manifest=manifest(port, config={"audit": {"ignore": {"PKSA-aaaa-0001": "accepted", "CVE-2025-0009": None, "GHSA-remote-log": "remote"}, "ignore-severity": ["low"], "abandoned": "report"}})),
        case("config-ignore-list", manifest=manifest(port, config={"audit": {"ignore": ["acme/web", "PKSA-dddd-0001"], "ignore-abandoned": ["acme/old"]}})),
        case("config-ignore-apply-block", manifest=manifest(port, config={"audit": {"ignore": {"acme/web": {"apply": "block"}, "acme/log": {"apply": "audit", "reason": "later"}}}})),
        case("policy-advisories", manifest=manifest(port, config={"policy": {"advisories": {"ignore": {"acme/web": "tracked", "acme/t*": [{"constraint": "^8", "reason": "dev only"}]}, "ignore-severity": {"medium": "noise"}}, "abandoned": {"audit": "ignore"}}})),
        case("policy-malware-ignore", manifest=manifest(port, config={"policy": {"malware": {"ignore": ["acme/evil"]}}})),
        case("policy-malware-report", manifest=manifest(port, config={"policy": {"malware": {"audit": "report"}, "abandoned": {"audit": "report"}}})),
        case("policy-malware-source", manifest=manifest(port, config={"policy": {"malware": {"ignore-source": ["aikido"]}, "abandoned": {"ignore": ["acme/*"]}}})),
        case("policy-off", manifest=manifest(port, config={"policy": False})),
        case("clean", manifest=manifest(port, require={"acme/util": "*"}, require_dev={}), lockfile=lock([LOCK_PACKAGES[2]], []), inst=installed([LOCK_PACKAGES[2]], [])),
        case("partial-install", inst=only_web),
        case("abandoned-only-fail", manifest=manifest(port, require={"acme/old": "*"}, require_dev={}), lockfile=lock([LOCK_PACKAGES[3]], []), inst=installed([LOCK_PACKAGES[3]], [])),
        case("abandoned-only-report", ["--abandoned=report"], manifest=manifest(port, require={"acme/old": "*"}, require_dev={}), lockfile=lock([LOCK_PACKAGES[3]], []), inst=installed([LOCK_PACKAGES[3]], [])),
        case("malware-only-fail", manifest=manifest(port, require={"acme/evil": "*"}, require_dev={}), lockfile=lock([LOCK_PACKAGES[5]], []), inst=installed([LOCK_PACKAGES[5]], [])),
        case("malware-only-report", manifest=manifest(port, require={"acme/evil": "*"}, require_dev={}, config={"policy": {"malware": {"audit": "report"}}}), lockfile=lock([LOCK_PACKAGES[5]], []), inst=installed([LOCK_PACKAGES[5]], [])),
        case("ignored-only", ["--ignore-severity=low", "--ignore-severity=high"], manifest=manifest(port, require={"acme/web": "*"}, require_dev={}), lockfile=lock([package("acme/web", "1.1.5")], []), inst=installed([package("acme/web", "1.1.5")], [])),
        case("missing-dir", missing=["acme/log", "acme/old"]),
        case("no-vendor", inst=None),
        case("no-vendor-no-requires", manifest=manifest(port, require={}, require_dev={}), inst=None),
        case("no-vendor-no-dev", ["--no-dev"], manifest=manifest(port, require={}), inst=None),
        case("locked-no-lock", ["--locked"], lockfile=None),
        case("direct-none", ["--direct"], manifest=manifest(port, require={"php": ">=8"}, require_dev={})),
        case("unreachable", manifest=manifest(port, repos=[{"type": "composer", "url": f"http://127.0.0.1:{port}"}, {"type": "composer", "url": f"http://127.0.0.1:{port}/down"}, {"packagist.org": False}])),
        case("unreachable-ignored", ["--ignore-unreachable"], manifest=manifest(port, repos=[{"type": "composer", "url": f"http://127.0.0.1:{port}"}, {"type": "composer", "url": f"http://127.0.0.1:{port}/down"}, {"packagist.org": False}])),
        case("unreachable-config", manifest=manifest(port, config={"audit": {"ignore-unreachable": True}}, repos=[{"type": "composer", "url": f"http://127.0.0.1:{port}"}, {"type": "composer", "url": f"http://127.0.0.1:{port}/down"}, {"packagist.org": False}])),
        case("cooldown-report", manifest=cool(audit="report", ignore={"acme/old": "accepted", "acme/test": {"on-audit": False}}),
             lockfile=lock(dated, dated_dev), inst=installed(dated, dated_dev)),
        case("cooldown-default-ignore", manifest=manifest(port, config={"policy": {"cooldown": century}}),
             lockfile=lock(dated, dated_dev), inst=installed(dated, dated_dev)),
        case("cooldown-locked", ["--locked"], manifest=cool(audit="report"), lockfile=lock(dated, dated_dev), inst=installed(dated, dated_dev)),
        case("cooldown-env-period", env={"COMPOSER_POLICY_COOLDOWN_PERIOD": "36500 days"},
             manifest=manifest(port, config={"policy": {"cooldown": {"audit": "report"}}}), lockfile=lock(dated, dated_dev), inst=installed(dated, dated_dev)),
        case("cooldown-env-bad", env={"COMPOSER_POLICY_COOLDOWN_PERIOD": "soon"}, manifest=cool(audit="report")),
        case("cooldown-off", manifest=manifest(port, config={"policy": {"cooldown": False}}), lockfile=lock(dated, dated_dev), inst=installed(dated, dated_dev)),
        case("cooldown-only-fail", **{**util_only, "manifest": manifest(port, require={"acme/util": "*"}, require_dev={}, config={"policy": {"cooldown": {**century, "audit": "fail"}}})}),
        case("cooldown-only-report", **{**util_only, "manifest": manifest(port, require={"acme/util": "*"}, require_dev={}, config={"policy": {"cooldown": {**century, "audit": "report"}}})}),
    ]


def repo_files():
    """The repository's GET routes, path to body."""
    files = {"/packages.json": {
        "packages": [],
        "metadata-url": "/p2/%package%.json",
        "security-advisories": {"metadata": True, "api-url": "/api/security-advisories/"},
        "filter": {"metadata": True, "lists": {"malware": {"enabled": True}}},
    }}
    for p in LOCK_PACKAGES + LOCK_DEV:
        name = p["name"]
        body = {"minified": "composer/2.0", "packages": {name: [{k: v for k, v in p.items() if k != "version_normalized"}]}}
        if name in FILTER:
            body["filter"] = FILTER[name]
        files[f"/p2/{name}.json"] = body
    return files


def serve(files):
    class Handler(http.server.BaseHTTPRequestHandler):
        def log_message(self, *a):
            pass

        def reply(self, code, body):
            data = json.dumps(body).encode() if body is not None else b""
            self.send_response(code)
            self.send_header("Content-Type", "application/json")
            self.send_header("Content-Length", str(len(data)))
            self.end_headers()
            self.wfile.write(data)

        def do_GET(self):
            if self.path in files:
                self.reply(200, files[self.path])
            else:
                self.reply(404, None)

        def do_POST(self):
            body = self.rfile.read(int(self.headers.get("Content-Length", 0))).decode()
            if self.path != "/api/security-advisories/":
                self.reply(404, None)
                return
            names = [v for k, vs in urllib.parse.parse_qs(body).items() if k.startswith("packages") for v in vs]
            self.reply(200, {"advisories": {n: ADVISORIES[n] for n in names if n in ADVISORIES}})

    server = http.server.ThreadingHTTPServer(("127.0.0.1", 0), Handler)
    threading.Thread(target=server.serve_forever, daemon=True).start()
    return server


def write_vendor(d, case):
    """A directory for each installed package but the case's `missing` ones: Composer drops a package whose
    directory is gone (`Factory::purgePackages`)."""
    inst = case["files"].get("vendor/composer/installed.json")
    for p in (inst or {}).get("packages", []):
        if p["name"] not in case["missing"]:
            os.makedirs(os.path.join(d, "vendor", p["name"]), exist_ok=True)


def summarize(stdout):
    """The data of a JSON report: advisory IDs by package, ignored ones with their reasons, abandoned packages with
    their replacements, the filtered packages with each entry's list and ID, how many repositories were unreachable,
    the packages in the cooldown with their version, date and its source, and whether each top-level value is a list
    or a map (PHP writes an empty array as a list)."""
    report = json.loads(stdout)
    ids = lambda m: {k: sorted(a["advisoryId"] for a in v) for k, v in (m or {}).items()}
    return {
        "advisories": ids(report.get("advisories") or {}),
        "ignored": {k: sorted([a["advisoryId"], a.get("ignoreReason")] for a in v) for k, v in (report.get("ignored-advisories") or {}).items()},
        "abandoned": report.get("abandoned") or {},
        "filter": {k: sorted([e["listName"], e.get("id")] for e in v) for k, v in (report.get("filter") or {}).items()},
        "unreachable": len(report.get("unreachable-repositories") or []),
        "cooldown": {k: [v["prettyVersion"], v["releaseDate"], v["source"]] for k, v in (report.get("cooldown") or {}).items()},
        "shape": {k: "list" if isinstance(v, list) else "map" for k, v in report.items()},
    }


def main():
    # The pinned Composer, never one on PATH, which may be another version.
    composer = ["php", os.path.join(ROOT, ".oracle/composer/composer.phar")]
    version = subprocess.run([*composer, "--version"], capture_output=True, text=True).stdout
    assert "Composer version 2.11.2 " in version, version
    files = repo_files()
    server = serve(files)
    port = server.server_address[1]
    out = {"advisories": ADVISORIES, "files": files, "cases": []}
    for c in cases(port):
        with tempfile.TemporaryDirectory() as d:
            for path, body in c["files"].items():
                full = os.path.join(d, path)
                os.makedirs(os.path.dirname(full), exist_ok=True)
                with open(full, "w") as f:
                    json.dump(body, f, indent=4)
            write_vendor(d, c)
            env = {**os.environ, "COMPOSER_CACHE_DIR": os.path.join(d, ".cache"), "COMPOSER_HOME": os.path.join(d, ".home"), "COMPOSER_NO_INTERACTION": "1", **c["env"]}
            run = subprocess.run([*composer, "audit", "--format=json", "--no-plugins", *c["args"]], cwd=d, env=env, capture_output=True, text=True)
        result = {"exit": run.returncode}
        try:
            result["report"] = summarize(run.stdout)
            # Composer's layout (`JsonFile::encode`), but where the cooldown counts from now, or an unreachable
            # repository is named (Pun names it in its own words).
            if not result["report"]["cooldown"] and not result["report"]["unreachable"]:
                result["stdout"] = run.stdout
        except ValueError:
            lines = [l.strip() for l in run.stderr.splitlines() if l.strip() and not l.strip().startswith(("In ", "audit [", "Composer could not", "Warning:"))]
            result["stderr"] = lines[0] if lines else ""
        print(c["name"], result, file=sys.stderr)
        # The port changes from run to run: the cases and Composer's messages name it as {port}.
        record = {**c, "composer": result}
        out["cases"].append(json.loads(json.dumps(record).replace(f"127.0.0.1:{port}", "127.0.0.1:{port}")))
    server.shutdown()
    with open(OUT, "w") as f:
        json.dump(out, f, indent=1, sort_keys=True)
        f.write("\n")


if __name__ == "__main__":
    main()
