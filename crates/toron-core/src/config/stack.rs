// governed-by: ADR-0007 (config precedence; stack.toml is the architecture proposal step 1)
#![forbid(unsafe_code)]

//! `stack.toml`: the one file that says where this machine's stack lives.
//!
//! toron and flywheel used to find the data root, the state dir, the daemon
//! URL and the pane plane from a dozen environment variables, each read
//! where it was needed. Two shells with different exports talked to two
//! different stores and nothing noticed. This file names them once:
//!
//! ```toml
//! store_id = "3f2a…"            # the data root's store id; clients compare /health
//! data_root = "/Users/me/.local/share/toron"
//! state_dir = "/Users/me/.local/state/toron"
//! toron_url = "http://127.0.0.1:18080/mcp"
//! flywheel_url = "http://127.0.0.1:18090"
//! plane = "rex"
//! ```
//!
//! Every key is optional. Precedence is: the environment variable named for
//! that value, then this file, then the built-in default. An environment
//! variable that disagrees with the file wins, and the first such override
//! in a process is reported on stderr so a stray export is never silent.
//!
//! Where the file lives: `$TORON_STACK`, else `<config home>/toron/stack.toml`
//! (`$XDG_CONFIG_HOME/toron/stack.toml`, then `~/.config/toron/stack.toml`).
//! A process under test resolves the config home inside its sandbox, so the
//! operator's real file is never read; an explicit `TORON_STACK` under test
//! counts only when it points into scratch space.

use std::path::{Path, PathBuf};
use std::sync::OnceLock;

use serde::{Deserialize, Serialize};

/// Environment variable that names the stack file explicitly.
pub const STACK_ENV: &str = "TORON_STACK";
/// File name inside `<config home>/toron/`.
pub const STACK_BASENAME: &str = "stack.toml";

/// The parsed file. Unknown keys are refused so a typo is loud.
#[derive(Debug, Clone, Default, PartialEq, Eq, Serialize, Deserialize)]
#[serde(deny_unknown_fields)]
pub struct StackFile {
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub store_id: Option<String>,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub data_root: Option<PathBuf>,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub state_dir: Option<PathBuf>,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub toron_url: Option<String>,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub flywheel_url: Option<String>,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub plane: Option<String>,
}

impl StackFile {
    /// Parse the file's text. Relative paths are refused: the file is read
    /// from many working directories.
    pub fn parse(text: &str) -> anyhow::Result<Self> {
        let file: StackFile = toml::from_str(text)?;
        for (key, path) in [
            ("data_root", &file.data_root),
            ("state_dir", &file.state_dir),
        ] {
            if let Some(path) = path
                && !path.is_absolute()
            {
                anyhow::bail!("stack.toml: `{key}` must be an absolute path, got {path:?}");
            }
        }
        if let Some(id) = &file.store_id
            && !crate::store_id::is_valid_store_id(id)
        {
            anyhow::bail!("stack.toml: `store_id` must be 32 lowercase hex characters, got {id:?}");
        }
        if let Some(plane) = &file.plane
            && !PLANES.contains(&plane.as_str())
        {
            anyhow::bail!(
                "stack.toml: `plane` must be one of {}, got {plane:?}",
                PLANES.join("|")
            );
        }
        Ok(file)
    }

    /// The file's text, as `toron stack init` writes it.
    pub fn render(&self) -> String {
        let mut out = String::from(
            "# The one address of this machine's toron stack (toron stack show).\n\
             # An environment variable of the same meaning overrides a key here.\n",
        );
        out.push_str(&toml::to_string(self).unwrap_or_default());
        out
    }
}

/// The multiplexer planes `plane` accepts (as `TORON_BACKEND` does).
pub const PLANES: [&str; 4] = ["auto", "rex", "superlogical", "hc"];

/// Pure: where the stack file is, from its inputs.
pub fn resolve_stack_path(
    explicit: Option<&Path>,
    xdg_config_home: Option<&Path>,
    home: Option<&Path>,
    sandbox: Option<&super::Sandbox>,
) -> Option<PathBuf> {
    if let Some(path) = explicit {
        return match sandbox {
            Some(sandbox) if !sandbox.is_scratch(path) => None,
            _ => Some(path.to_path_buf()),
        };
    }
    let path = match xdg_config_home {
        Some(dir) => dir.join("toron").join(STACK_BASENAME),
        None => home?.join(".config").join("toron").join(STACK_BASENAME),
    };
    // A test never reads the operator's real stack file.
    match sandbox {
        Some(sandbox) if !sandbox.is_scratch(&path) => None,
        _ => Some(path),
    }
}

/// Where this process looks for the stack file.
pub fn stack_path() -> Option<PathBuf> {
    let explicit = std::env::var_os(STACK_ENV)
        .filter(|v| !v.is_empty())
        .map(PathBuf::from);
    resolve_stack_path(
        explicit.as_deref(),
        super::home_env("XDG_CONFIG_HOME").as_deref(),
        super::home_env("HOME").as_deref(),
        super::ambient_sandbox().as_ref(),
    )
}

/// Read the file at `path`. A missing file is an empty stack; an unreadable
/// or malformed one is an error.
pub fn load_from(path: &Path) -> anyhow::Result<StackFile> {
    match std::fs::read_to_string(path) {
        Ok(text) => {
            StackFile::parse(&text).map_err(|e| anyhow::anyhow!("{}: {e:#}", path.display()))
        }
        Err(e) if e.kind() == std::io::ErrorKind::NotFound => Ok(StackFile::default()),
        Err(e) => Err(anyhow::anyhow!("read {}: {e}", path.display())),
    }
}

/// This process's stack file, read once. A malformed file is reported on
/// stderr once and treated as empty, so path resolution never panics; the
/// `toron stack show` and `doctor` verbs surface the error itself through
/// [`load_from`].
pub fn current() -> &'static StackFile {
    static STACK: OnceLock<StackFile> = OnceLock::new();
    STACK.get_or_init(|| {
        let Some(path) = stack_path() else {
            return StackFile::default();
        };
        match load_from(&path) {
            Ok(file) => file,
            Err(e) => {
                eprintln!("toron: ignoring a stack file that does not parse: {e:#}");
                StackFile::default()
            }
        }
    })
}

/// Where a resolved value came from.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize)]
#[serde(rename_all = "snake_case")]
pub enum Source {
    Env,
    StackFile,
    Default,
}

/// Pure: pick a value by the stack precedence. When the environment
/// overrides a different file value, `on_override` is called with both.
pub fn pick<T: PartialEq + Clone>(
    env: Option<T>,
    file: Option<T>,
    default: impl FnOnce() -> T,
    on_override: impl FnOnce(&T, &T),
) -> (T, Source) {
    match (env, file) {
        (Some(env), Some(file)) => {
            if env != file {
                on_override(&env, &file);
            }
            (env, Source::Env)
        }
        (Some(env), None) => (env, Source::Env),
        (None, Some(file)) => (file, Source::StackFile),
        (None, None) => (default(), Source::Default),
    }
}

/// Say once per key that `stack.toml` wins over an older per-tool setting
/// (flywheel's `[mail.toron] url`, `[backend] multiplexer`) that disagrees.
pub fn report_shadowed(legacy: &str, key: &str, legacy_value: &str, file: &str) {
    if legacy_value == file {
        return;
    }
    static SEEN: OnceLock<std::sync::Mutex<std::collections::BTreeSet<String>>> = OnceLock::new();
    let seen = SEEN.get_or_init(Default::default);
    let mut seen = seen.lock().unwrap_or_else(|e| e.into_inner());
    if seen.insert(key.to_string()) {
        eprintln!(
            "toron: stack.toml {key} = {file} wins over {legacy} = {legacy_value}; remove the older setting"
        );
    }
}

/// Say once per key that an environment variable overrides `stack.toml`.
pub fn report_override(var: &str, key: &str, env: &str, file: &str) {
    static SEEN: OnceLock<std::sync::Mutex<std::collections::BTreeSet<String>>> = OnceLock::new();
    let seen = SEEN.get_or_init(Default::default);
    let mut seen = seen.lock().unwrap_or_else(|e| e.into_inner());
    if seen.insert(key.to_string()) {
        eprintln!("toron: {var}={env} overrides stack.toml {key} = {file}");
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn an_empty_file_is_an_empty_stack() {
        assert_eq!(StackFile::parse("").unwrap(), StackFile::default());
    }

    #[test]
    fn every_key_round_trips() {
        let file = StackFile {
            store_id: Some("0123456789abcdef0123456789abcdef".into()),
            data_root: Some("/srv/toron".into()),
            state_dir: Some("/srv/toron-state".into()),
            toron_url: Some("http://127.0.0.1:18080/mcp".into()),
            flywheel_url: Some("http://127.0.0.1:18090".into()),
            plane: Some("rex".into()),
        };
        assert_eq!(StackFile::parse(&file.render()).unwrap(), file);
    }

    #[test]
    fn a_typo_is_refused() {
        let err = StackFile::parse("data_rot = \"/x\"").unwrap_err();
        assert!(format!("{err:#}").contains("data_rot"), "{err:#}");
    }

    #[test]
    fn a_relative_root_is_refused() {
        let err = StackFile::parse("data_root = \"toron\"").unwrap_err();
        assert!(format!("{err:#}").contains("absolute"), "{err:#}");
    }

    #[test]
    fn a_malformed_store_id_is_refused() {
        let err = StackFile::parse("store_id = \"nope\"").unwrap_err();
        assert!(format!("{err:#}").contains("store_id"), "{err:#}");
    }

    #[test]
    fn an_unknown_plane_is_refused() {
        assert!(StackFile::parse("plane = \"rex\"").is_ok());
        let err = StackFile::parse("plane = \"tmux\"").unwrap_err();
        assert!(format!("{err:#}").contains("plane"), "{err:#}");
    }

    #[test]
    fn the_path_prefers_the_explicit_then_xdg_then_home() {
        let p = |e: Option<&str>, x: Option<&str>, h: Option<&str>| {
            resolve_stack_path(e.map(Path::new), x.map(Path::new), h.map(Path::new), None)
        };
        assert_eq!(
            p(Some("/a/s.toml"), Some("/x"), Some("/h")),
            Some("/a/s.toml".into())
        );
        assert_eq!(
            p(None, Some("/x"), Some("/h")),
            Some("/x/toron/stack.toml".into())
        );
        assert_eq!(
            p(None, None, Some("/h")),
            Some("/h/.config/toron/stack.toml".into())
        );
        assert_eq!(p(None, None, None), None);
    }

    #[test]
    fn under_test_an_explicit_path_outside_scratch_is_ignored() {
        let sandbox = crate::config::Sandbox {
            kind: crate::config::SandboxKind::TestBinary,
            temp_dir: "/tmp".into(),
            root: "/tmp/toron-test-root-1".into(),
        };
        assert_eq!(
            resolve_stack_path(
                Some(Path::new("/Users/me/.config/toron/stack.toml")),
                None,
                None,
                Some(&sandbox)
            ),
            None
        );
        assert_eq!(
            resolve_stack_path(
                Some(Path::new("/tmp/x/stack.toml")),
                None,
                None,
                Some(&sandbox)
            ),
            Some("/tmp/x/stack.toml".into())
        );
        assert_eq!(
            resolve_stack_path(None, None, Some(Path::new("/Users/me")), Some(&sandbox)),
            None,
            "a test never reads the real stack file"
        );
        assert_eq!(
            resolve_stack_path(None, Some(Path::new("/tmp/cfg")), None, Some(&sandbox)),
            Some("/tmp/cfg/toron/stack.toml".into())
        );
    }

    #[test]
    fn the_environment_wins_and_a_disagreement_is_reported() {
        let mut reported = None;
        let (v, s) = pick(Some(1), Some(2), || 3, |e, f| reported = Some((*e, *f)));
        assert_eq!((v, s), (1, Source::Env));
        assert_eq!(reported, Some((1, 2)));

        let mut reported = false;
        let (v, s) = pick(Some(2), Some(2), || 3, |_, _| reported = true);
        assert_eq!((v, s, reported), (2, Source::Env, false));

        let (v, s) = pick(None, Some(2), || 3, |_, _| {});
        assert_eq!((v, s), (2, Source::StackFile));
        let (v, s) = pick(None::<i32>, None, || 3, |_, _| {});
        assert_eq!((v, s), (3, Source::Default));
    }

    #[test]
    fn a_missing_file_is_empty_and_a_bad_one_is_an_error() {
        let dir = tempfile::tempdir().unwrap();
        assert_eq!(
            load_from(&dir.path().join("none.toml")).unwrap(),
            StackFile::default()
        );
        let bad = dir.path().join("bad.toml");
        std::fs::write(&bad, "plane = [").unwrap();
        assert!(load_from(&bad).is_err());
    }
}
