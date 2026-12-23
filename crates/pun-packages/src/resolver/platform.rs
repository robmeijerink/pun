use crate::error::{Context, Result, bail};
use crate::php::sha1;
use crate::version::normalize;
use pcre2::bytes::Regex;
use serde_json::{Map, Value, json};
use std::path::{Path, PathBuf};
use std::process::Command;
use std::sync::LazyLock;

pub const COMPOSER: &str = "2.11.2";
/// `Composer::RELEASE_DATE` of that version, which `--version` prints.
pub const COMPOSER_RELEASE_DATE: &str = "2026-11-10 10:09:37";
pub const PLUGIN_API: &str = "2.11.0";
pub const RUNTIME_API: &str = "2.2.2";

const PROBE: &str = r#"
$out = ['php' => PHP_VERSION, 'debug' => (bool) PHP_DEBUG, 'zts' => defined('PHP_ZTS') && PHP_ZTS,
    'bits64' => PHP_INT_SIZE === 8, 'ipv6' => defined('AF_INET6') || @inet_pton('::') !== false, 'ext' => [], 'lib' => []];
$loaded = get_loaded_extensions();
foreach ($loaded as $name) {
    if ($name === 'standard' || $name === 'Core') continue;
    $out['ext'][] = [$name, phpversion($name) ?: '0'];
}
$lib = function ($name, $version, $description = null, $replaces = [], $provides = []) use (&$out) {
    if ($version !== null) $out['lib'][] = [$name, (string) $version, array_values($replaces), array_values($provides), $description];
};
$c = fn ($n) => defined($n) ? constant($n) : null;
$info = function ($e) { ob_start(); (new ReflectionExtension($e))->info(); return (string) ob_get_clean(); };
$m = fn ($re, $s) => preg_match($re, $s, $g) ? $g : null;
$alpha = fn ($a) => strlen($a) * (-ord('a') + 1) + array_sum(array_map('ord', str_split($a)));
$id = fn ($v) => sprintf('%d.%d.%d', $v / 10000, (int) ($v / 100) % 100, $v % 100);
$openssl = function ($v, &$fips) use ($alpha) {
    $fips = false;
    if (!preg_match('/^(?<version>[0-9.]+)(?<patch>[a-z]{0,2})(?<suffix>(?:-?(?:dev|pre|alpha|beta|rc|fips)[\d]*)*)(?:-\w+)?(?: \(.+?\))?$/', $v, $g)) return null;
    $patch = version_compare($g['version'], '3.0.0', '<') ? '.'.$alpha($g['patch']) : '';
    $fips = strpos($g['suffix'], 'fips') !== false;
    return rtrim($g['version'].$patch.strtr('-'.ltrim($g['suffix'], '-'), ['-fips' => '', '-pre' => '-alpha']), '-');
};
foreach ($loaded as $name) {
    switch ($name) {
        case 'amqp':
            $i = $info($name);
            if ($g = $m('/^librabbitmq version => (?<v>.+)$/im', $i)) $lib($name.'-librabbitmq', $g['v'], 'AMQP librabbitmq version');
            if ($g = $m('/^AMQP protocol version => (?<v>.+)$/im', $i)) $lib($name.'-protocol', str_replace('-', '.', $g['v']), 'AMQP protocol version');
            break;
        case 'bz2':
            if ($g = $m('/^BZip2 Version => (?<v>.*),/im', $info($name))) $lib($name, $g['v']);
            break;
        case 'curl':
            $lib($name, curl_version()['version']);
            $i = $info($name);
            if ($g = $m('{^SSL Version => (?<l>[^\r\n/]+)/(?<v>[^\r\n]+?)\r?$}im', $i)) {
                $l = strtolower($g['l']);
                if ($l === 'openssl') {
                    $v = $openssl($g['v'], $fips);
                    $lib($name.'-openssl'.($fips ? '-fips' : ''), $v, 'curl OpenSSL version ('.$v.')', [], $fips ? ['curl-openssl'] : []);
                } else {
                    if (str_starts_with($l, '(securetransport)') && ($s = $m('{^\(securetransport\) ([a-z0-9]+)}', $l))) {
                        [$short, $ssl] = ['securetransport', 'curl-'.$s[1]];
                    } else {
                        [$short, $ssl] = [$l, 'curl-openssl'];
                    }
                    $lib($name.'-'.$short, $g['v'], 'curl '.$l.' version ('.$g['v'].')', [$ssl]);
                }
            }
            if ($g = $m('{^libSSH Version => (?<l>[^\r\n/]+)/(?<v>.+?)(?:/.*)?$}im', $i)) $lib($name.'-'.strtolower($g['l']), $g['v'], 'curl '.$g['l'].' version');
            if ($g = $m('{^ZLib Version => (?<v>.+)$}im', $i)) $lib($name.'-zlib', $g['v'], 'curl zlib version');
            break;
        case 'date':
            $i = $info($name);
            if ($g = $m('/^timelib version => (?<v>.+)$/im', $i)) $lib($name.'-timelib', $g['v'], 'date timelib version');
            if (($s = $m('/^Timezone Database => (?<s>internal|external)$/im', $i))
                && ($g = $m('/^"Olson" Timezone Database Version => (?<v>.+?)(?:\.system)?$/im', $i))) {
                if ($s['s'] === 'external' && in_array('timezonedb', $loaded, true)) $lib('timezonedb-zoneinfo', $g['v'], 'zoneinfo ("Olson") database for date (replaced by timezonedb)', [$name.'-zoneinfo']);
                else $lib($name.'-zoneinfo', $g['v'], 'zoneinfo ("Olson") database for date');
            }
            break;
        case 'fileinfo':
            if ($g = $m('/^libmagic => (?<v>.+)$/im', $info($name))) $lib($name.'-libmagic', $g['v'], 'fileinfo libmagic version');
            break;
        case 'gd':
            $lib($name, $c('GD_VERSION'));
            $i = $info($name);
            if (($g = $m('/^libJPEG Version => (?<v>.+?)(?: compatible)?$/im', $i)) && ($j = $m('/^(?<a>\d+)(?<b>[a-z]*)$/', $g['v']))) $lib($name.'-libjpeg', $j['a'].'.'.$alpha($j['b']), 'libjpeg version for gd');
            if ($g = $m('/^libPNG Version => (?<v>.+)$/im', $i)) $lib($name.'-libpng', $g['v'], 'libpng version for gd');
            if ($g = $m('/^FreeType Version => (?<v>.+)$/im', $i)) $lib($name.'-freetype', $g['v'], 'freetype version for gd');
            if ($g = $m('/^libXpm Version => (?<v>\d+)$/im', $i)) $lib($name.'-libxpm', $id((int) $g['v']), 'libxpm version for gd');
            break;
        case 'gmp': $lib($name, $c('GMP_VERSION')); break;
        case 'iconv': $lib($name, $c('ICONV_VERSION')); break;
        case 'intl':
            $i = $info($name);
            if (defined('INTL_ICU_VERSION')) $lib('icu', INTL_ICU_VERSION, 'The ICU unicode and globalization support library');
            elseif ($g = $m('/^ICU version => (?<v>.+)$/im', $i)) $lib('icu', $g['v'], 'The ICU unicode and globalization support library');
            if (($g = $m('/^ICU TZData version => (?<v>.*)$/im', $i)) && ($z = $m('/^(?<y>\d{4})(?<r>[a-z]*)$/', $g['v']))) $lib('icu-zoneinfo', $z['y'].'.'.$alpha($z['r']), 'zoneinfo ("Olson") database for icu');
            if (class_exists('ResourceBundle') && ($b = ResourceBundle::create('root', 'ICUDATA', false)) !== null) $lib('icu-cldr', $b->get('Version'), 'ICU CLDR project version');
            if (class_exists('IntlChar')) $lib('icu-unicode', implode('.', array_slice(IntlChar::getUnicodeVersion(), 0, 3)), 'ICU unicode version');
            break;
        case 'imagick':
            $v = (new Imagick())->getVersion();
            if ($g = $m('/^ImageMagick (?<v>[\d.]+)(?:-(?<p>\d+))?/', $v['versionString'])) $lib($name.'-imagemagick', $g['v'].(isset($g['p']) ? '.'.$g['p'] : ''), null, ['imagick']);
            break;
        case 'ldap':
            $i = $info($name);
            if (($g = $m('/^Vendor Version => (?<v>\d+)$/im', $i)) && ($n = $m('/^Vendor Name => (?<n>.+)$/im', $i))) $lib($name.'-'.strtolower($n['n']), $id((int) $g['v']), $n['n'].' version of ldap');
            break;
        case 'libxml':
            $lib($name, $c('LIBXML_DOTTED_VERSION'), 'libxml library version', [], array_map(fn ($e) => $e.'-libxml', array_intersect($loaded, ['dom', 'simplexml', 'xml', 'xmlreader', 'xmlwriter'])));
            break;
        case 'mbstring':
            $i = $info($name);
            if ($g = $m('/^libmbfl version => (?<v>.+)$/im', $i)) $lib($name.'-libmbfl', $g['v'], 'mbstring libmbfl version');
            if (PHP_VERSION_ID < 80600 && defined('MB_ONIGURUMA_VERSION')) $lib($name.'-oniguruma', MB_ONIGURUMA_VERSION, 'mbstring oniguruma version');
            elseif ($g = $m('/^(?:oniguruma|Multibyte regex \(oniguruma\)) version => (?<v>.+)$/im', $i)) $lib($name.'-oniguruma', $g['v'], 'mbstring oniguruma version');
            break;
        case 'memcached':
            if ($g = $m('/^libmemcached version => (?<v>.+)$/im', $info($name))) $lib($name.'-libmemcached', $g['v'], 'libmemcached version');
            break;
        case 'openssl':
            if ($g = $m('{^(?:OpenSSL|LibreSSL)?\s*(?<v>\S+)}i', OPENSSL_VERSION_TEXT)) {
                $v = $openssl($g['v'], $fips);
                $lib($name.($fips ? '-fips' : ''), $v, OPENSSL_VERSION_TEXT, [], $fips ? [$name] : []);
            }
            break;
        case 'pcre':
            $lib($name, preg_replace('{^(\S+).*}', '$1', PCRE_VERSION));
            if ($g = $m('/^PCRE Unicode Version => (?<v>.+)$/im', $info($name))) $lib($name.'-unicode', $g['v'], 'PCRE Unicode version support');
            break;
        case 'mysqlnd': case 'pdo_mysql':
            if ($g = $m('/^(?:Client API version|Version) => mysqlnd (?<v>.+?) /mi', $info($name))) $lib($name.'-mysqlnd', $g['v'], 'mysqlnd library version for '.$name);
            break;
        case 'mongodb':
            $i = $info($name);
            if ($g = $m('/^libmongoc bundled version => (?<v>.+)$/im', $i)) $lib($name.'-libmongoc', $g['v'], 'libmongoc version of mongodb');
            if ($g = $m('/^libbson bundled version => (?<v>.+)$/im', $i)) $lib($name.'-libbson', $g['v'], 'libbson version of mongodb');
            break;
        case 'pgsql':
            if (defined('PGSQL_LIBPQ_VERSION')) { $lib('pgsql-libpq', PGSQL_LIBPQ_VERSION, 'libpq for pgsql'); break; }
        case 'pdo_pgsql':
            if ($g = $m('/^PostgreSQL\(libpq\) Version => (?<v>.*)$/im', $info($name))) $lib($name.'-libpq', $g['v'], 'libpq for '.$name);
            break;
        case 'pq':
            if ($g = $m('/^libpq => (?<c>.+) => (?<v>.+)$/im', $info($name))) $lib($name.'-libpq', $g['v'], 'libpq for '.$name);
            break;
        case 'rdkafka':
            if (defined('RD_KAFKA_VERSION')) { $k = RD_KAFKA_VERSION; $lib($name.'-librdkafka', sprintf('%d.%d.%d', ($k & 0x7F000000) >> 24, ($k & 0x00FF0000) >> 16, ($k & 0x0000FF00) >> 8), 'librdkafka for '.$name); }
            break;
        case 'libsodium': case 'sodium': $lib('libsodium', $c('SODIUM_LIBRARY_VERSION')); break;
        case 'sqlite3': case 'pdo_sqlite':
            if ($g = $m('/^SQLite Library => (?<v>.+)$/im', $info($name))) $lib($name.'-sqlite', $g['v']);
            break;
        case 'ssh2':
            if ($g = $m('/^libssh2 version => (?<v>.+)$/im', $info($name))) $lib($name.'-libssh2', $g['v']);
            break;
        case 'xsl':
            $lib('libxslt', $c('LIBXSLT_DOTTED_VERSION'), null, ['xsl']);
            if ($g = $m('/^libxslt compiled against libxml Version => (?<v>.+)$/im', $info('xsl'))) $lib('libxslt-libxml', $g['v'], 'libxml version libxslt is compiled against');
            break;
        case 'yaml':
            if ($g = $m('/^LibYAML Version => (?<v>.+)$/im', $info('yaml'))) $lib($name.'-libyaml', $g['v'], 'libyaml version of yaml');
            break;
        case 'zip':
            if (defined('ZipArchive::LIBZIP_VERSION')) $lib($name.'-libzip', ZipArchive::LIBZIP_VERSION, null, ['zip']);
            break;
        case 'zlib':
            if (defined('ZLIB_VERSION')) $lib($name, ZLIB_VERSION);
            elseif ($g = $m('/^Linked Version => (?<v>.+)$/im', $info($name))) $lib($name, $g['v']);
            break;
    }
}
$dirs = array_merge([PHP_CONFIG_FILE_PATH, PHP_CONFIG_FILE_SCAN_DIR, (string) ini_get('extension_dir')], explode(PATH_SEPARATOR, (string) getenv('PHP_INI_SCAN_DIR')));
$scanned = array_map('trim', explode(',', (string) php_ini_scanned_files()));
$out['ini'] = array_values(array_filter(array_merge([(string) php_ini_loaded_file()], $scanned)));
$out['inputs'] = array_values(array_unique(array_filter(array_merge([PHP_BINARY, (string) php_ini_loaded_file()], $dirs, $scanned))));
echo json_encode($out);
"#;

static LEADING: LazyLock<Regex> =
    LazyLock::new(|| Regex::new(r"^(\d+\.\d+\.\d+(?:\.\d+)?)").expect("valid pattern"));
static PHP_BASE: LazyLock<Regex> =
    LazyLock::new(|| Regex::new(r"^([^~+-]+)").expect("valid pattern"));

fn first(re: &Regex, s: &str) -> Option<String> {
    let c = re.captures(s.as_bytes()).ok()??;
    Some(String::from_utf8_lossy(c.get(1)?.as_bytes()).into_owned())
}

fn package(name: &str, version: &str, description: &str) -> Map<String, Value> {
    let mut m = Map::new();
    m.insert("name".into(), name.into());
    m.insert("version".into(), version.into());
    m.insert("description".into(), description.into());
    m
}

pub fn detect(
    php: &str,
    overrides: Option<&Map<String, Value>>,
    cache: Option<&Path>,
) -> Result<Vec<Map<String, Value>>> {
    from_probe(&probe_cached(php, cache)?, overrides)
}

/// `detect`, and after its packages those `config.platform` turns off (`false`), as `show --platform` lists them
/// (`PlatformRepository::getDisabledPackages`): at the version detected, said to be disabled.
pub fn detect_with_disabled(
    php: &str,
    overrides: Option<&Map<String, Value>>,
    cache: Option<&Path>,
) -> Result<Vec<Map<String, Value>>> {
    let (mut packages, disabled) = split(&probe_cached(php, cache)?, overrides)?;
    packages.extend(disabled);
    Ok(packages)
}

/// What `php` reports about itself, as JSON.
pub fn probe(php: &str) -> Result<Value> {
    let output = crate::env::apply(&mut Command::new(php))
        .args(["-d", "display_errors=stderr", "-r", PROBE])
        .output()
        .with_context(|| format!("can't run {php} to read the platform"))?;
    if !output.status.success() {
        bail!(
            "{php} failed to report the platform: {}",
            String::from_utf8_lossy(&output.stderr).trim()
        );
    }
    serde_json::from_slice(&output.stdout).context("the platform probe printed invalid JSON")
}

/// `probe`, kept in `cache` as uv keeps an interpreter's facts: the answer is reused while the binary, its ini
/// files, the ini and extension directories and `PHPRC`/`PHP_INI_SCAN_DIR` are what they were when PHP was asked.
pub fn probe_cached(php: &str, cache: Option<&Path>) -> Result<Value> {
    let Some(cache) = cache else {
        return probe(php);
    };
    let resolved = which(php).unwrap_or_else(|| PathBuf::from(php));
    let env = |k: &str| std::env::var(k).unwrap_or_default();
    // The probe's own text too: a probe that reads more makes the files of an older one useless.
    let key = format!(
        "{}\0{}\0{}\0{}",
        resolved.display(),
        env("PHPRC"),
        env("PHP_INI_SCAN_DIR"),
        sha1(PROBE.as_bytes())
    );
    let file = cache
        .join("php")
        .join(format!("{}.json", sha1(key.as_bytes())));
    let stamps = |inputs: &Value| -> Value {
        let mut paths: Vec<&str> = vec![];
        paths.extend(
            inputs
                .as_array()
                .into_iter()
                .flatten()
                .filter_map(Value::as_str),
        );
        let resolved = resolved.to_string_lossy();
        paths.push(&resolved);
        Value::Array(
            paths
                .iter()
                .map(|p| json!([p, stamp(Path::new(p))]))
                .collect(),
        )
    };
    if let Ok(text) = std::fs::read(&file)
        && let Ok(cached) = serde_json::from_slice::<Value>(&text)
        && cached["stamps"] == stamps(&cached["probe"]["inputs"])
    {
        return Ok(cached["probe"].clone());
    }
    let probed = probe(php)?;
    let entry = json!({"stamps": stamps(&probed["inputs"]), "probe": probed});
    // Best effort, as Composer's cache: a failed write only costs a probe next time.
    let _ = crate::fetch::store(&file, entry.to_string().as_bytes());
    Ok(probed)
}

/// A file's modification time in nanoseconds and its size, or `null` when it is missing.
fn stamp(path: &Path) -> Value {
    let Ok(m) = std::fs::metadata(path) else {
        return Value::Null;
    };
    let mtime = m
        .modified()
        .ok()
        .and_then(|t| t.duration_since(std::time::UNIX_EPOCH).ok())
        .map_or(0, |d| d.as_nanos());
    json!([mtime.to_string(), m.len()])
}

/// The program `PATH` runs for `name`, resolved through symlinks.
fn which(name: &str) -> Option<PathBuf> {
    if name.contains('/') {
        return std::fs::canonicalize(name).ok();
    }
    std::env::split_paths(&std::env::var_os("PATH")?)
        .map(|dir| dir.join(name))
        .find(|p| p.is_file())
        .and_then(|p| std::fs::canonicalize(p).ok())
}

/// The php.ini files PHP loaded, as Composer's `IniHelper::getAll` lists them in its hints.
pub fn ini_files(probe: &Value) -> Vec<String> {
    (probe["ini"].as_array().into_iter().flatten())
        .filter_map(Value::as_str)
        .map(String::from)
        .collect()
}

pub fn from_probe(
    probe: &Value,
    overrides: Option<&Map<String, Value>>,
) -> Result<Vec<Map<String, Value>>> {
    Ok(split(probe, overrides)?.0)
}

/// The platform's packages, and those `config.platform` disables.
type Split = (Vec<Map<String, Value>>, Vec<Map<String, Value>>);

fn split(probe: &Value, overrides: Option<&Map<String, Value>>) -> Result<Split> {
    apply(detected(probe), overrides)
}

/// The packages `PlatformRepository` finds: Composer's, PHP's, the extensions and the libraries the probe reports.
fn detected(probe: &Value) -> Vec<Map<String, Value>> {
    let mut detected = vec![
        package("composer", COMPOSER, "Composer package"),
        package("composer-plugin-api", PLUGIN_API, "The Composer Plugin API"),
        package(
            "composer-runtime-api",
            RUNTIME_API,
            "The Composer Runtime API",
        ),
    ];
    let php_version = probe["php"].as_str().unwrap_or("0");
    let php_version = match normalize(php_version) {
        Ok(_) => php_version.to_string(),
        Err(_) => first(&PHP_BASE, php_version).unwrap_or_else(|| "0".into()),
    };
    detected.push(package("php", &php_version, "The PHP interpreter"));
    for (flag, name, description) in [
        (
            "debug",
            "php-debug",
            "The PHP interpreter, with debugging symbols",
        ),
        (
            "zts",
            "php-zts",
            "The PHP interpreter, with Zend Thread Safety",
        ),
        ("bits64", "php-64bit", "The PHP interpreter, 64bit"),
        ("ipv6", "php-ipv6", "The PHP interpreter, with IPv6 support"),
    ] {
        if probe[flag] == Value::Bool(true) {
            detected.push(package(name, &php_version, description));
        }
    }
    for ext in probe["ext"].as_array().into_iter().flatten() {
        let (name, version) = (
            ext[0].as_str().unwrap_or_default(),
            ext[1].as_str().unwrap_or("0"),
        );
        // `addExtension`: a version Composer can't read is cut to its leading numbers, and said in full.
        let (shown, extra) = match normalize(version) {
            Ok(_) => (version.to_string(), String::new()),
            Err(_) => (
                first(&LEADING, version).unwrap_or_else(|| "0".into()),
                format!(" (actual version: {version})"),
            ),
        };
        let mut p = package(
            &format!("ext-{}", name.to_ascii_lowercase().replace(' ', "-")),
            &shown,
            &format!("The {name} PHP extension{extra}"),
        );
        p.insert("type".into(), "php-ext".into());
        if name == "uuid" {
            p.insert("replace".into(), json!({"lib-uuid": "self.version"}));
        }
        detected.push(p);
    }
    let mut seen = vec![];
    for lib in probe["lib"].as_array().into_iter().flatten() {
        let (short, version) = (
            lib[0].as_str().unwrap_or_default(),
            lib[1].as_str().unwrap_or_default(),
        );
        let name = format!("lib-{short}");
        if normalize(version).is_err()
            || !crate::version::is_platform(&name)
            || seen.contains(&name)
        {
            continue;
        }
        seen.push(name.clone());
        let description = match lib[4].as_str() {
            Some(d) => d.to_string(),
            None => format!("The {short} library"),
        };
        let mut p = package(&name, version, &description);
        for (key, i) in [("replace", 2), ("provide", 3)] {
            let links: Map<String, Value> = (lib[i].as_array().into_iter().flatten())
                .filter_map(Value::as_str)
                .map(|t| {
                    (
                        format!("lib-{}", t.to_ascii_lowercase()),
                        Value::from("self.version"),
                    )
                })
                .collect();
            if !links.is_empty() {
                p.insert(key.into(), Value::Object(links));
            }
        }
        detected.push(p);
    }
    detected
}

/// `config.platform` over the `detected` packages: each override first, then the detected packages it leaves, and
/// apart from them those it disables.
fn apply(
    detected: Vec<Map<String, Value>>,
    overrides: Option<&Map<String, Value>>,
) -> Result<Split> {
    let overrides = overrides.cloned().unwrap_or_default();
    let mut out = vec![];
    for (key, version) in &overrides {
        let name = key.to_ascii_lowercase();
        if !crate::version::is_platform(&name) {
            bail!("Invalid platform package name in config.platform: {name}");
        }
        if let Some(v) = version.as_str() {
            normalize(v).with_context(|| format!("config.platform.{name}"))?;
            // The package keeps the name as config.platform spells it.
            out.push(overridden(key, v));
        }
    }
    let php_override = (overrides.iter())
        .find(|(k, _)| k.eq_ignore_ascii_case("php"))
        .and_then(|(_, v)| v.as_str());
    let mut disabled = vec![];
    for mut p in detected {
        let name = p["name"].as_str().unwrap_or_default().to_string();
        if overrides.keys().any(|k| k.eq_ignore_ascii_case(&name)) {
            let same = |o: &&mut Map<String, Value>| {
                o["name"]
                    .as_str()
                    .is_some_and(|n| n.eq_ignore_ascii_case(&name))
            };
            if let Some(o) = out.iter_mut().find(same) {
                compared(o, &p);
            } else {
                // `false`: `addDisabledPackage`.
                let description = p["description"].as_str().unwrap_or_default();
                let description = format!("{description}. Package disabled via config.platform");
                p.insert("description".into(), description.into());
                p.insert("extra".into(), json!({"config.platform": true}));
                disabled.push(p);
            }
            continue;
        }
        if let Some(v) = php_override
            && name.starts_with("php-")
        {
            let mut o = overridden(&name, v);
            compared(&mut o, &p);
            out.push(o);
            continue;
        }
        out.push(p);
    }
    Ok((out, disabled))
}

fn overridden(name: &str, version: &str) -> Map<String, Value> {
    let mut p = package(name, version, "Package overridden via config.platform");
    p.insert("extra".into(), json!({"config.platform": true}));
    p
}

/// `PlatformRepository::addPackage` on a detected package that `config.platform` overrides: the overriding package's
/// description says how the two versions compare.
fn compared(overriding: &mut Map<String, Value>, detected: &Map<String, Value>) {
    let version = |p: &Map<String, Value>| p["version"].as_str().unwrap_or_default().to_string();
    let (theirs, ours) = (version(detected), version(overriding));
    let actual = if normalize(&theirs).ok() == normalize(&ours).ok() {
        "same as actual".to_string()
    } else {
        format!("actual: {theirs}")
    };
    let description = format!(
        "{}, {actual}",
        overriding["description"].as_str().unwrap_or_default()
    );
    overriding.insert("description".into(), description.into());
}

#[cfg(test)]
mod tests {
    use super::*;

    fn names(list: &[Map<String, Value>]) -> Vec<String> {
        list.iter()
            .map(|p| {
                format!(
                    "{} {}",
                    p["name"].as_str().unwrap(),
                    p["version"].as_str().unwrap()
                )
            })
            .collect()
    }

    #[test]
    fn applies_overrides_as_composer() {
        let probe = json!({"php": "8.5.12~ubuntu", "bits64": true, "ipv6": false, "debug": false, "zts": false,
            "ext": [["Zend OPcache", "8.5.12"], ["mongodb", "2.1.1beta"], ["odd", "1.2.3-weird7"], ["uuid", "1.0"]],
            "lib": [["openssl", "3.0.13", [], []], ["libxml", "2.9.14", [], ["dom"]], ["libxml", "2.9.14", [], []], ["bad", "x", [], []],
                ["zip-libzip", "1.10.1", ["zip"], []], ["bad name", "1.0", [], []]]});
        let got = from_probe(&probe, None).unwrap();
        assert_eq!(
            names(&got),
            [
                "composer 2.11.2",
                "composer-plugin-api 2.11.0",
                "composer-runtime-api 2.2.2",
                "php 8.5.12",
                "php-64bit 8.5.12",
                "ext-zend-opcache 8.5.12",
                "ext-mongodb 2.1.1beta",
                "ext-odd 1.2.3",
                "ext-uuid 1.0",
                "lib-openssl 3.0.13",
                "lib-libxml 2.9.14",
                "lib-zip-libzip 1.10.1",
            ]
        );
        assert_eq!(got[10]["provide"], json!({"lib-dom": "self.version"}));
        assert_eq!(got[11]["replace"], json!({"lib-zip": "self.version"}));
        assert_eq!(got[8]["replace"], json!({"lib-uuid": "self.version"}));
        let overrides = json!({"php": "8.4.1", "ext-mongodb": false, "ext-gone": "1.0"});
        let got = from_probe(&probe, overrides.as_object()).unwrap();
        assert_eq!(
            names(&got)[..6],
            [
                "php 8.4.1",
                "ext-gone 1.0",
                "composer 2.11.2",
                "composer-plugin-api 2.11.0",
                "composer-runtime-api 2.2.2",
                "php-64bit 8.4.1"
            ]
        );
        assert!(!names(&got).iter().any(|n| n.starts_with("ext-mongodb")));
        assert!(from_probe(&probe, json!({"laravel/x": "1"}).as_object()).is_err());
    }

    /// The descriptions Composer 2.11.2's `PlatformRepository` gives (as `show --platform` prints them, checked against
    /// the pinned composer.phar on this machine's PHP with and without config.platform): its own for Composer and PHP,
    /// an extension's with a version it can't read said in full, a library's from the probe or "The x library", and an
    /// overriding package's with how the actual version compares. A disabled package is kept apart, said disabled,
    /// and an override keeps the name as config.platform spells it.
    #[test]
    fn describes_packages_as_composer() {
        let probe = json!({"php": "8.5.12", "bits64": true, "ipv6": true, "debug": false, "zts": false,
            "ext": [["Zend OPcache", "8.5.12"], ["odd", "1.2.3-weird7"], ["json", "8.5.12"]],
            "lib": [["curl-zlib", "1.3.1", [], [], "curl zlib version"], ["gmp", "6.3.0", [], [], null]]});
        let description = |list: &[Map<String, Value>], name: &str| {
            let p = list.iter().find(|p| p["name"] == name).unwrap();
            p["description"].as_str().unwrap().to_string()
        };
        let (got, disabled) = split(&probe, None).unwrap();
        assert!(disabled.is_empty());
        for (name, want) in [
            ("composer", "Composer package"),
            ("composer-plugin-api", "The Composer Plugin API"),
            ("composer-runtime-api", "The Composer Runtime API"),
            ("php", "The PHP interpreter"),
            ("php-64bit", "The PHP interpreter, 64bit"),
            ("php-ipv6", "The PHP interpreter, with IPv6 support"),
            ("ext-zend-opcache", "The Zend OPcache PHP extension"),
            (
                "ext-odd",
                "The odd PHP extension (actual version: 1.2.3-weird7)",
            ),
            ("lib-curl-zlib", "curl zlib version"),
            ("lib-gmp", "The gmp library"),
        ] {
            assert_eq!(description(&got, name), want, "{name}");
        }
        let overrides = json!({"PHP": "8.4.1", "ext-json": false, "ext-gone": "1.0", "Ext-Odd": "1.2.3",
            "lib-gmp": "6.3.0"});
        let (got, disabled) = split(&probe, overrides.as_object()).unwrap();
        for (name, want) in [
            (
                "PHP",
                "Package overridden via config.platform, actual: 8.5.12",
            ),
            (
                "php-64bit",
                "Package overridden via config.platform, actual: 8.5.12",
            ),
            ("ext-gone", "Package overridden via config.platform"),
            (
                "Ext-Odd",
                "Package overridden via config.platform, same as actual",
            ),
            (
                "lib-gmp",
                "Package overridden via config.platform, same as actual",
            ),
        ] {
            assert_eq!(description(&got, name), want, "{name}");
        }
        assert!(!names(&got).iter().any(|n| n.starts_with("ext-json")));
        assert_eq!(names(&disabled), ["ext-json 8.5.12"]);
        assert_eq!(
            description(&disabled, "ext-json"),
            "The json PHP extension. Package disabled via config.platform"
        );
    }

    /// The cached probe is reused until one of its inputs changes, and a directory PHP is told to scan for ini files
    /// that doesn't exist yet is an input too: creating it re-probes.
    #[test]
    fn the_probe_is_cached_until_an_input_changes() {
        use std::os::unix::fs::PermissionsExt;
        let t = std::env::temp_dir().join(format!("pun-probe-{}", std::process::id()));
        let _ = std::fs::remove_dir_all(&t);
        std::fs::create_dir_all(&t).unwrap();
        let scan = t.join("conf.d");
        let php = t.join("php");
        let script = format!(
            "#!/bin/sh\nPHP_INI_SCAN_DIR={} exec php \"$@\"\n",
            scan.display()
        );
        std::fs::write(&php, script).unwrap();
        std::fs::set_permissions(&php, std::fs::Permissions::from_mode(0o755)).unwrap();
        let (php, cache) = (php.to_str().unwrap(), t.join("cache"));
        let first = probe_cached(php, Some(&cache)).unwrap();
        let file = std::fs::read_dir(cache.join("php"))
            .unwrap()
            .next()
            .unwrap()
            .unwrap()
            .path();
        let mut entry: Value = serde_json::from_slice(&std::fs::read(&file).unwrap()).unwrap();
        entry["probe"]["php"] = "0.0.1".into();
        std::fs::write(&file, entry.to_string()).unwrap();
        assert_eq!(probe_cached(php, Some(&cache)).unwrap()["php"], "0.0.1");
        std::fs::create_dir(&scan).unwrap();
        assert_eq!(
            probe_cached(php, Some(&cache)).unwrap()["php"],
            first["php"]
        );
        std::fs::remove_dir_all(&t).unwrap();
    }

    #[test]
    fn reads_the_system_php() {
        let got = detect("php", None, None).unwrap();
        assert!(
            names(&got).iter().any(|n| n.starts_with("php 8.")),
            "{:?}",
            names(&got)
        );
        assert!(detect("/nonexistent/php", None, None).is_err());
        // A package config.platform turns off comes after the others, at its detected version (json is always
        // there), and the probe gives a library without a description of its own Composer's.
        let all =
            detect_with_disabled("php", json!({"ext-json": false}).as_object(), None).unwrap();
        let last = all.last().unwrap();
        assert_eq!(last["name"], "ext-json");
        assert_eq!(
            last["description"],
            "The json PHP extension. Package disabled via config.platform"
        );
        let pcre = all.iter().find(|p| p["name"] == "lib-pcre").unwrap();
        assert_eq!(pcre["description"], "The pcre library");
        assert_eq!(
            detect("false", None, None).unwrap_err().to_string(),
            "false failed to report the platform: "
        );
    }
}
