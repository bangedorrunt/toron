//! `toron stack show|init`: the one address of this machine's stack.
//!
//! `stack.toml` names the store id, the data root, the state dir, the toron
//! and flywheel URLs and the multiplexer plane. Every toron and flywheel
//! process reads it; an environment variable of the same meaning still wins
//! and says so on stderr. `show` prints what this process resolves and where
//! each value came from; `init` writes the file from what it resolves now.

use std::path::{Path, PathBuf};

use serde_json::{Value, json};
use toron_core::config::stack::{self, Source, StackFile};

use crate::cli::{StackCommand, StackInitArgs};
use crate::output::{OutputFormat, render_json};

/// The toron daemon's default address (toron `serve`).
const DEFAULT_TORON_URL: &str = "http://127.0.0.1:18080/mcp";

pub fn run(cmd: &StackCommand, format: OutputFormat) -> anyhow::Result<()> {
    match cmd {
        StackCommand::Show => {
            let path = stack::stack_path();
            let file = match &path {
                Some(path) => stack::load_from(path)?,
                None => StackFile::default(),
            };
            render_json(&show(path.as_deref(), &file), format);
            Ok(())
        }
        StackCommand::Init(args) => init(args, format),
    }
}

fn env(name: &str) -> Option<String> {
    std::env::var(name).ok().filter(|v| !v.trim().is_empty())
}

fn row(value: Option<String>, source: Source) -> Value {
    json!({ "value": value, "source": source })
}

fn pick_row(env_value: Option<String>, file: Option<String>, default: Option<String>) -> Value {
    match (env_value, file) {
        (Some(v), _) => row(Some(v), Source::Env),
        (None, Some(v)) => row(Some(v), Source::StackFile),
        (None, None) => row(default, Source::Default),
    }
}

/// Pure enough to test: the resolved stack, value by value.
fn show(path: Option<&Path>, file: &StackFile) -> Value {
    let data_root = toron_core::config::durable_data_dir();
    let data_root_source = if env("TORON_DATA_DIR").is_some() {
        Source::Env
    } else if file.data_root.as_deref() == Some(data_root.as_path()) {
        Source::StackFile
    } else {
        Source::Default
    };
    let state_dir = toron_core::config::state_dir();
    let state_dir_source = if file.state_dir.as_deref() == Some(state_dir.as_path()) {
        Source::StackFile
    } else {
        Source::Default
    };
    let store_on_disk = toron_core::store_id::read_store_id(&data_root).unwrap_or(None);
    let store_note = match (&file.store_id, &store_on_disk) {
        (Some(named), Some(disk)) if named != disk => Some(format!(
            "stack.toml names store {named}, but the data root holds store {disk}"
        )),
        _ => None,
    };
    json!({
        "path": path.map(|p| p.display().to_string()),
        "exists": path.is_some_and(Path::exists),
        "store_id": {
            "value": file.store_id.clone().or(store_on_disk.clone()),
            "source": if file.store_id.is_some() { Source::StackFile } else { Source::Default },
            "on_disk": store_on_disk,
            "note": store_note,
        },
        "data_root": row(Some(data_root.display().to_string()), data_root_source),
        "state_dir": row(Some(state_dir.display().to_string()), state_dir_source),
        "toron_url": pick_row(env("TORON_MCP_URL"), file.toron_url.clone(), Some(DEFAULT_TORON_URL.into())),
        "flywheel_url": pick_row(None, file.flywheel_url.clone(), None),
        "plane": pick_row(env("TORON_BACKEND"), file.plane.clone(), Some("auto".into())),
    })
}

/// The file `init` writes: what this process resolves now, plus the store id
/// of the resolved data root (created if the root has none yet).
fn build(args: &StackInitArgs, data_root: &Path, state_dir: &Path) -> anyhow::Result<StackFile> {
    let store_id = toron_core::store_id::load_or_create_store_id(data_root)?;
    let file = StackFile {
        store_id: Some(store_id),
        data_root: Some(absolute(data_root)?),
        state_dir: Some(absolute(state_dir)?),
        toron_url: Some(
            args.toron_url
                .clone()
                .or_else(crate::mailbox_source::configured_daemon_url)
                .unwrap_or_else(|| DEFAULT_TORON_URL.into()),
        ),
        flywheel_url: args.flywheel_url.clone(),
        plane: args.plane.clone(),
    };
    // Validate what we are about to write the same way a reader will.
    StackFile::parse(&file.render())?;
    Ok(file)
}

fn absolute(path: &Path) -> anyhow::Result<PathBuf> {
    Ok(if path.is_absolute() {
        path.to_path_buf()
    } else {
        std::env::current_dir()?.join(path)
    })
}

fn init(args: &StackInitArgs, format: OutputFormat) -> anyhow::Result<()> {
    let Some(path) = args.path.clone().or_else(stack::stack_path) else {
        anyhow::bail!(
            "toron stack init: no HOME or XDG_CONFIG_HOME, so there is no default path; pass --path"
        );
    };
    if path.exists() && !args.force {
        anyhow::bail!(
            "toron stack init: {} already exists; pass --force to replace it (toron stack show prints it)",
            path.display()
        );
    }
    let data_root = toron_core::config::durable_data_dir();
    let state_dir = toron_core::config::state_dir();
    let file = build(args, &data_root, &state_dir)?;
    if let Some(dir) = path.parent() {
        std::fs::create_dir_all(dir)?;
    }
    let tmp = path.with_extension("toml.tmp");
    std::fs::write(&tmp, file.render())?;
    std::fs::rename(&tmp, &path)?;
    render_json(
        &json!({ "path": path.display().to_string(), "written": file }),
        format,
    );
    Ok(())
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn init_writes_the_data_roots_store_id_and_absolute_paths() {
        let root = tempfile::tempdir().unwrap();
        let state = tempfile::tempdir().unwrap();
        let args = StackInitArgs {
            path: None,
            force: false,
            toron_url: Some("http://127.0.0.1:19999/mcp".into()),
            flywheel_url: None,
            plane: Some("rex".into()),
        };
        let file = build(&args, root.path(), state.path()).unwrap();
        let on_disk = toron_core::store_id::read_store_id(root.path())
            .unwrap()
            .unwrap();
        assert_eq!(file.store_id.as_deref(), Some(on_disk.as_str()));
        assert_eq!(file.data_root.as_deref(), Some(root.path()));
        assert_eq!(
            file.toron_url.as_deref(),
            Some("http://127.0.0.1:19999/mcp")
        );
        assert_eq!(file.flywheel_url, None);
        let back = StackFile::parse(&file.render()).unwrap();
        assert_eq!(back, file);
    }

    #[test]
    fn init_refuses_a_plane_a_reader_would_refuse() {
        let root = tempfile::tempdir().unwrap();
        let args = StackInitArgs {
            path: None,
            force: false,
            toron_url: None,
            flywheel_url: None,
            plane: Some("tmux".into()),
        };
        assert!(build(&args, root.path(), root.path()).is_err());
    }

    #[test]
    fn show_names_each_source() {
        let file = StackFile {
            plane: Some("hc".into()),
            ..StackFile::default()
        };
        let v = show(None, &file);
        if std::env::var_os("TORON_BACKEND").is_none() {
            assert_eq!(v["plane"]["value"], "hc");
            assert_eq!(v["plane"]["source"], "stack_file");
        }
        assert_eq!(v["exists"], false);
    }
}
