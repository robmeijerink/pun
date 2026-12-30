//! `pun composer policy`: Composer 2.11.2's `PolicyCommand`, which adds a source to a custom dependency policy in
//! composer.json, or in the global config.json.

use crate::Exit;
use crate::composer::Globals;
use anyhow::Result;
use pun_packages::composer_config::{Words, policy};

#[derive(clap::Args)]
pub(crate) struct PolicyArgs {
    /// What to do: `add-source`.
    action: Option<String>,
    /// The custom dependency policy.
    name: Option<String>,
    /// The source's type (`url`), or the whole source as JSON.
    arg1: Option<String>,
    /// The source's URL, after its type.
    arg2: Option<String>,
    /// Use the global config.json (in `COMPOSER_HOME`).
    #[arg(short = 'g', long)]
    global: bool,
    /// Another composer.json or config.json.
    #[arg(short = 'f', long, value_name = "FILE")]
    file: Option<String>,
    #[command(flatten)]
    taken: crate::composer::Taken,
}

/// `pun composer policy`: `tryComposer` first, as every Composer command runs it, then the command itself.
pub(crate) fn run(a: &PolicyArgs, globals: &Globals) -> Result<Exit> {
    crate::install::try_composer(globals.working_dir.as_ref())?;
    let (here, dirs) = crate::composer_config::here_and_dirs(globals)?;
    let words = Words {
        action: a.action.as_deref(),
        name: a.name.as_deref(),
        arg1: a.arg1.as_deref(),
        arg2: a.arg2.as_deref(),
    };
    let outcome = policy(
        &here,
        &dirs,
        &crate::composer_config::env(),
        a.global,
        a.file.as_deref(),
        &words,
    )?;
    print!("{}", outcome.stdout);
    eprint!("{}", outcome.stderr);
    Ok(Exit::Success)
}
