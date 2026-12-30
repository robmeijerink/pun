//! `pun composer search`: Composer 2.11.2's `SearchCommand`, which asks the installed packages, the platform's and
//! each repository for the packages (or with --only-vendor the vendors) that match the words, and lists them.

use crate::Exit;
use crate::composer::Globals;
use crate::install::{Unloaded, fetcher, print_warnings, project_without_lock};
use anyhow::{Result, bail};
use pun_packages::resolver::pool::{ArrayRepository, Repository};
use pun_packages::resolver::repos;
use pun_packages::resolver::search::{Mode, Query, in_packages, sanitize, truthy};
use serde_json::Value;
use std::io::Write;

#[derive(clap::Args)]
pub(crate) struct SearchArgs {
    /// The words to search for.
    tokens: Vec<String>,
    /// Search only in package names.
    #[arg(short = 'N', long)]
    only_name: bool,
    /// Search only for vendor names; the results are the vendors.
    #[arg(short = 'O', long)]
    only_vendor: bool,
    /// Search only for packages of this type.
    #[arg(short = 't', long = "type", value_name = "TYPE")]
    kind: Option<String>,
    /// The format of the output: text or json.
    #[arg(short = 'f', long, default_value = "text")]
    format: String,
    #[command(flatten)]
    taken: crate::composer::Taken,
}

/// `pun composer search`.
pub(crate) fn run(a: &SearchArgs, globals: &Globals) -> Result<Exit> {
    let dir = globals.working_dir.as_ref();
    // `tryComposer`, as every Composer command runs it: JSON it can't read, or a refused environment, stops it; no
    // composer.json, or one Composer refuses, leaves the command without the project.
    let project = match project_without_lock(dir) {
        Ok(project) => Some(project),
        Err(e)
            if matches!(
                Unloaded::of(&e),
                Some(Unloaded::Missing | Unloaded::Refused)
            ) =>
        {
            None
        }
        Err(e) => return Err(e),
    };
    // Symfony checks the arguments only after `initialize`.
    if a.tokens.is_empty() {
        bail!("Not enough arguments (missing: \"tokens\").");
    }
    if a.format != "text" && a.format != "json" {
        eprintln!(
            "Unsupported format \"{}\". See help for supported formats.",
            a.format
        );
        return Ok(Exit::Failure);
    }
    // Without a project, `createComposerInstance` with an empty composer.json here: its vendor dir, and the
    // repositories of the global config.
    let project = match project {
        Some(project) => project,
        None => crate::install::bare_project(dir)?,
    };
    let mode = match (a.only_name, a.only_vendor) {
        (true, true) => bail!("--only-name and --only-vendor cannot be used together"),
        (true, false) => Mode::Name,
        (false, true) => Mode::Vendor,
        (false, false) => Mode::Fulltext,
    };
    let words = a.tokens.join(" ");
    let text = if mode == Mode::Fulltext {
        words
    } else {
        pun_packages::php::preg_quote(&words)
    };
    let query = Query {
        text: &text,
        mode,
        kind: a.kind.as_deref(),
    };
    // The installed packages, the platform's (`new PlatformRepository`, without `config.platform`), then each
    // repository in its order.
    let installed = crate::composer::local_repository(&project, a.taken.no_plugins)?;
    let views = installed
        .packages()
        .map(|view| (view.package, view.data.clone()));
    let mut results: Vec<Value> = (in_packages(views, &query)?.into_iter())
        .map(Value::Object)
        .collect();
    let mut arena = vec![];
    // `PlatformRepository::search` finds no vendor: the platform's packages have none.
    if mode != Mode::Vendor {
        let detected = pun_packages::resolver::platform::detect(
            &crate::install::php_binary(&project.root)?,
            None,
            crate::composer::pun_cache().as_deref(),
        )?;
        results.extend(ArrayRepository::of(detected).search(0, &mut arena, &query)?);
    }
    let downloads = fetcher(&project.root, &project.manifest)?;
    let global = crate::update::global_config()?;
    let env = |k: &str| pun_packages::env::var(k);
    let mut repositories = repos::open(
        &project.root,
        &project.manifest,
        global.as_ref().and_then(|g| g.get("repositories")),
        &downloads,
        &env,
    )?;
    for (index, repository) in repositories.iter_mut().enumerate() {
        results.extend(repository.search(index + 1, &mut arena, &query)?);
        // The warnings its answers carried, as Composer prints them when they come.
        for notice in repository.take_notices() {
            eprintln!("{}", crate::console::format(&notice, false));
        }
    }
    print_warnings(&downloads);
    let mut out = std::io::stdout().lock();
    if a.format == "json" {
        writeln!(
            out,
            "{}",
            crate::composer::encode_json(&Value::Array(results))
        )?;
    } else {
        for line in lines(&results, crate::console::width().max(80)) {
            // `ConsoleIO::write` takes the control codes out, then Symfony's formatter the tags.
            writeln!(out, "{}", crate::console::format(&sanitize(&line), false))?;
        }
    }
    Ok(Exit::Success)
}

/// The text output: each name padded to the longest name and one space, then `! Abandoned ! ` for an abandoned
/// package, then the description, cut to the terminal's width with `...`. Composer counts the warning's
/// `<warning>` tags in what is left for the description, and cuts it by bytes, as PHP's `substr` does.
fn lines(results: &[Value], width: usize) -> Vec<Vec<u8>> {
    let field = |r: &Value, key: &str| match r.get(key) {
        Some(Value::String(s)) => s.clone(),
        None | Some(Value::Null) => String::new(),
        Some(other) => other.to_string(),
    };
    let name_length = results
        .iter()
        .map(|r| field(r, "name").len())
        .max()
        .unwrap_or(0)
        + 1;
    let mut out = vec![];
    for result in results {
        let name = field(result, "name");
        let mut description = field(result, "description").into_bytes();
        let abandoned = result.get("abandoned").is_some_and(truthy);
        let (warning, counted) = if abandoned {
            ("! Abandoned ! ", 33)
        } else {
            ("", 0)
        };
        let remaining = i64::try_from(width).unwrap_or(i64::MAX)
            - i64::try_from(name_length + counted).unwrap_or(0)
            - 2;
        if i64::try_from(description.len()).unwrap_or(i64::MAX) > remaining {
            description = substr(&description, remaining - 3);
            description.extend_from_slice(b"...");
        }
        let mut line = name.clone().into_bytes();
        line.resize(name_length.max(name.len()), b' ');
        line.extend_from_slice(warning.as_bytes());
        line.extend_from_slice(&description);
        out.push(line);
    }
    out
}

/// PHP's `substr($text, 0, $length)`: the first `length` bytes, or with a negative one all but the last `-length`.
fn substr(text: &[u8], length: i64) -> Vec<u8> {
    let len = i64::try_from(text.len()).unwrap_or(i64::MAX);
    let end = if length < 0 {
        (len + length).max(0)
    } else {
        length.min(len)
    };
    text[..usize::try_from(end).unwrap_or(0)].to_vec()
}
