//! `pun composer clear-cache` (`clearcache`, `cc`): Composer 2.11.2's `clear-cache`, which empties Composer's cache
//! directories, or with `--gc` garbage-collects them; Pun's own package caches go with a full clear.

use crate::Exit;
use crate::composer::Globals;
use anyhow::Result;
use pun_packages::composer_config::Config;
use pun_packages::fetch::composer_dirs;

#[derive(clap::Args)]
pub(crate) struct ClearCacheArgs {
    #[command(flatten)]
    pub(crate) taken: crate::composer::Taken,
    /// Only collect the garbage: files past `cache-files-ttl`, then the least recently used past `cache-files-maxsize`,
    /// repository metadata past `cache-ttl`, and VCS mirrors past `cache-ttl`.
    #[arg(long)]
    gc: bool,
}

pub(crate) fn run(a: &ClearCacheArgs, globals: &Globals) -> Result<Exit> {
    // `tryComposer`: the project's config when the project loads, else the global one, also when Composer refuses
    // composer.json (the schema or `RootPackageLoader`). JSON it can't read, or an environment it refuses, stops it.
    let dir = globals.working_dir.as_ref();
    let project = match crate::install::project_without_lock(dir) {
        Ok(project) => Some(project),
        Err(e)
            if matches!(
                crate::install::Unloaded::of(&e),
                Some(crate::install::Unloaded::Missing | crate::install::Unloaded::Refused)
            ) =>
        {
            None
        }
        Err(e) => return Err(e),
    };
    let root = match &project {
        Some(p) => p.root.clone(),
        None => crate::install::bare_project(dir)?.root,
    };
    let (home, cache) = composer_dirs().unzip();
    let mut config = Config::of_project(
        &root,
        project.as_ref().map(|p| &p.manifest),
        home.as_deref(),
        cache.as_deref(),
        pun_packages::env::var("COMPOSER_AUTH"),
        std::rc::Rc::new(pun_packages::env::var),
    );
    let now = std::time::SystemTime::now()
        .duration_since(std::time::UNIX_EPOCH)
        .map_or(0, |d| d.as_secs().cast_signed());
    let mut said = pun_packages::clear_cache::run(&mut config, a.gc, now)?;
    // Pun's own package caches go with a full clear: the repository metadata it parsed from Composer's, and the
    // store of unpacked packages, which vendor/ holds hard links, clones or copies of, so a project keeps its files.
    if !a.gc
        && let Some(cache) = crate::composer::pun_cache()
    {
        // Never while an install links from the store, or a resolution keeps metadata: wait for them, unless this
        // runs under the pun command that holds them (as its script or plugin), which waits for this one.
        let above = pun_packages::store::held_above(&cache);
        let lock = pun_packages::store::lock_caches(&cache, true, || {
            if !above {
                eprintln!("Waiting for the other pun commands using Pun's package caches");
            }
            !above
        });
        let mut lines = vec![];
        if let Ok(_lock) = lock {
            for (what, dir) in [
                ("repository metadata", "metadata"),
                ("package store", "store"),
            ] {
                let dir = cache.join(dir);
                if dir.is_dir() {
                    lines.push(format!("Clearing cache (Pun's {what}): {}", dir.display()));
                    std::fs::remove_dir_all(&dir)?;
                }
            }
        } else {
            lines.push(
                "Leaving Pun's package caches as they are: the pun command running this one uses them".into(),
            );
        }
        let at = said.len() - 1;
        said.splice(at..at, lines);
    }
    for line in said {
        eprintln!("{line}");
    }
    Ok(Exit::Success)
}
