//! `pun composer fund`: Composer 2.11.2's `FundCommand`. The funding links of the installed packages, grouped by
//! vendor and link: a package's default branch in the repositories gives them when it has any (fetched for all the
//! packages at once), else the installed version does.

use crate::Exit;
use crate::composer::Globals;
use crate::install::{fetcher, print_warnings, project};
use anyhow::Result;
use pcre2::bytes::Regex;
use pun_packages::resolver::repos;
use pun_packages::resolver::search::sanitize;
use serde_json::{Map, Value};
use std::collections::BTreeMap;
use std::fmt::Write as _;

#[derive(clap::Args)]
pub(crate) struct FundArgs {
    #[command(flatten)]
    pub(crate) taken: crate::composer::Taken,
    /// The output: `text` or `json`.
    #[arg(short = 'f', long, default_value = "text")]
    format: String,
}

/// By vendor, then by link: the packages of that vendor behind the link.
type Fundings = BTreeMap<String, Vec<(String, Vec<String>)>>;

pub(crate) fn run(a: &FundArgs, globals: &Globals) -> Result<Exit> {
    let project = project(globals.working_dir.as_ref(), false)?;
    let installed = crate::composer::local_repository(&project, a.taken.no_plugins)?;
    let mut wanted: Vec<&str> = vec![];
    for p in installed
        .packages()
        .filter(|p| p.package.alias_of.is_none())
    {
        if !wanted.contains(&p.package.name.as_str()) {
            wanted.push(&p.package.name);
        }
    }

    let mut fundings = Fundings::new();
    if !wanted.is_empty() {
        let fetcher = fetcher(&project.root, &project.manifest)?;
        let global = crate::update::global_config()?;
        let env = |k: &str| pun_packages::env::var(k);
        let mut repos = repos::open(
            &project.root,
            &project.manifest,
            global.as_ref().and_then(|g| g.get("repositories")),
            &fetcher,
            &env,
        )?;
        let names: Vec<String> = wanted.iter().map(|n| (*n).to_string()).collect();
        for repo in &mut repos {
            for data in repo.default_branches(&names)? {
                let pretty = data
                    .get("name")
                    .and_then(Value::as_str)
                    .unwrap_or_default()
                    .to_string();
                let name = pretty.to_ascii_lowercase();
                if wanted.contains(&name.as_str()) && insert(&mut fundings, &pretty, &data) {
                    wanted.retain(|n| *n != name);
                }
            }
        }
        print_warnings(&fetcher);
        for p in installed.packages() {
            if p.package.alias_of.is_none() && wanted.contains(&p.package.name.as_str()) {
                insert(&mut fundings, &p.package.pretty_name, p.data);
            }
        }
    }

    // Each link's packages by name: the repositories answer in no set order.
    for links in fundings.values_mut() {
        for (_, packages) in links.iter_mut() {
            packages.sort();
        }
    }
    let mut out = String::new();
    match a.format.as_str() {
        "json" => {
            let json: Map<String, Value> = (fundings.iter())
                .map(|(vendor, links)| {
                    let links: Map<String, Value> = (links.iter())
                        .map(|(url, packages)| (url.clone(), packages.clone().into()))
                        .collect();
                    (vendor.clone(), Value::Object(links))
                })
                .collect();
            let _ = writeln!(
                out,
                "{}",
                crate::composer::encode_json(&Value::Object(json))
            );
        }
        "text" if fundings.is_empty() => {
            let _ = writeln!(
                out,
                "No funding links were found in your package dependencies."
            );
        }
        "text" => {
            for (vendor, links) in &fundings {
                let _ = writeln!(out, "{vendor}");
                for (url, packages) in links {
                    let _ = writeln!(out, "  {}  {url}", packages.join(", "));
                }
            }
        }
        format => {
            eprintln!("Unsupported format \"{format}\". See help for supported formats.");
            return Ok(Exit::Failure);
        }
    }
    print!("{}", sanitize(&out));
    Ok(Exit::Success)
}

/// `FundCommand::insertFundingData`: each funding link of a package with a URL, a GitHub account as its sponsors
/// page. False when the package has no `funding` list.
fn insert(fundings: &mut Fundings, pretty_name: &str, data: &Map<String, Value>) -> bool {
    static GITHUB: std::sync::LazyLock<Regex> = std::sync::LazyLock::new(|| {
        Regex::new(r"^https://github.com/([^/]+)$").expect("valid pattern")
    });
    let Some(list) = data
        .get("funding")
        .and_then(Value::as_array)
        .filter(|l| !l.is_empty())
    else {
        return false;
    };
    let (vendor, name) = pretty_name.split_once('/').unwrap_or((pretty_name, ""));
    for option in list {
        let url = match option.get("url") {
            Some(Value::String(u)) if !u.is_empty() && u != "0" => u.as_str(),
            _ => continue,
        };
        let github = option.get("type").and_then(Value::as_str) == Some("github");
        let url = match GITHUB.captures(url.as_bytes()).ok().flatten() {
            Some(c) if github => format!(
                "https://github.com/sponsors/{}",
                String::from_utf8_lossy(&c[1])
            ),
            _ => url.to_string(),
        };
        let links = fundings.entry(vendor.to_string()).or_default();
        match links.iter_mut().find(|(u, _)| *u == url) {
            Some((_, packages)) => packages.push(name.to_string()),
            None => links.push((url, vec![name.to_string()])),
        }
    }
    true
}
