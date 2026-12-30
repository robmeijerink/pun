//! `pun composer status`: Composer 2.11.2's `StatusCommand`: the installed packages changed locally, with
//! unpushed commits, or checked out at another commit than the locked one, with Composer's exit codes. The report
//! is Pun's own.

use crate::Exit;
use crate::composer::{Globals, color, pun_cache, verbose};
use crate::install::{InstallArgs, fetcher, project};
use crate::render::{Look, Role, plural};
use anyhow::Result;
use pun_packages::resolver::search::sanitize;
use pun_packages::status::{Sources, status};
use std::path::Path;

#[derive(clap::Args)]
pub(crate) struct StatusArgs {
    /// Skip the Composer plugins.
    #[arg(long)]
    no_plugins: bool,
    /// Skip the `pre-status-cmd` and `post-status-cmd` scripts.
    #[arg(long)]
    no_scripts: bool,
}

/// `pun composer status`; `-v` lists what changed in each package.
#[expect(clippy::too_many_lines, reason = "one report, section by section")]
pub(crate) fn run(a: &StatusArgs, globals: &Globals) -> Result<Exit> {
    let project = project(globals.working_dir.as_ref(), false)?;
    // Composer opens the local repository first (`requireComposer`), and drops the packages whose directory is gone.
    let local = crate::composer::local_repository(&project, a.no_plugins)?;
    let events = InstallArgs {
        no_plugins: a.no_plugins,
        no_scripts: a.no_scripts,
        ..InstallArgs::default()
    };
    crate::composer::finish(project.dispatch(&events, "pre-status-cmd"), false)?;
    pun_packages::status::downloaders(local.packages())?;
    let vendor =
        pun_packages::install::dirs(&project.root.to_string_lossy(), &project.manifest).vendor;
    let vendor = Path::new(&vendor);
    let installed = pun_packages::installed::read_installed(vendor)?;
    let fetcher = fetcher(&project.root, &project.manifest)?;
    let cache = pun_cache();
    let sources = Sources {
        fetcher: &fetcher,
        cache: cache.as_deref(),
        root: &project.root,
    };
    let found = status(vendor, &installed, &sources);

    let detail = verbose();
    let look = Look::stdout(color());
    let err = Look::stderr(color());
    let shown = |path: &Path| {
        let path = path
            .strip_prefix(&project.here)
            .or_else(|_| path.strip_prefix(&project.root))
            .unwrap_or(path)
            .display()
            .to_string();
        sanitize(path)
    };
    if found.code() == 0 {
        eprintln!(
            " {} No local changes",
            err.paint(Role::Ok, err.glyph("✔", "ok"))
        );
    }
    let header = |role: Role, glyph: (&str, &str), what: &str, n: usize| {
        println!(
            " {} {what} in {}:",
            look.paint(role, look.glyph(glyph.0, glyph.1)),
            plural(n, "package", "packages")
        );
    };
    if !found.changes.is_empty() {
        header(
            Role::Error,
            ("✖", "x"),
            "Local changes",
            found.changes.len(),
        );
        for (path, lines) in &found.changes {
            println!("   {}", shown(path));
            if detail {
                for line in lines {
                    println!(
                        "     {}",
                        sanitize(line.replace(&format!("{}/", project.root.display()), ""))
                    );
                }
            }
        }
    }
    if !found.unpushed.is_empty() {
        header(
            Role::Warning,
            ("⚠", "!"),
            "Unpushed changes on the current branch",
            found.unpushed.len(),
        );
        for (path, text) in &found.unpushed {
            println!("   {}", shown(path));
            if detail {
                for line in text.lines() {
                    println!("     {}", sanitize(line));
                }
            }
        }
    }
    if !found.versions.is_empty() {
        header(
            Role::Warning,
            ("⚠", "!"),
            "Version variations",
            found.versions.len(),
        );
        let arrow = look.glyph("→", "->");
        for (path, (version, reference), (now, commit)) in &found.versions {
            if detail {
                println!(
                    "   {}  {} ({}) {arrow} {} ({})",
                    shown(path),
                    sanitize(version),
                    sanitize(reference),
                    sanitize(now),
                    sanitize(commit)
                );
            } else {
                println!("   {}", shown(path));
            }
        }
    }
    if found.code() != 0 && !detail {
        eprintln!(
            "   {}",
            err.paint(Role::Dim, "run with -v to see what changed")
        );
    }
    crate::composer::finish(project.dispatch(&events, "post-status-cmd"), false)?;
    match found.code() {
        0 => Ok(Exit::Success),
        code => std::process::exit(i32::from(code)),
    }
}
