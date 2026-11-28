//! Shell completion script generation.
//!
//! `generate_shell_completion` prints a completion script for a clap command,
//! or installs it into the completion directory of the user's shell.

use std::path::{Path, PathBuf};

use anyhow::{Context, Result};
use clap::Command;
use clap_complete::Shell;

/// Generate a shell completion script for the given shell.
///
/// When `install` is true, the completion file is written to the shell specific completion directory
/// and its path is returned.
/// Otherwise the completion script is printed to stdout.
///
/// # Errors
/// Returns an error if:
/// - The shell completion directory cannot be determined or created
/// - The completion file cannot be generated or written
pub fn generate_shell_completion(
    shell: Shell,
    mut command: Command,
    install: bool,
    command_name: &str,
) -> Result<Option<PathBuf>> {
    if install {
        let home = home::home_dir().context("Failed to get home directory")?;
        let out_dir = shell_completion_dir_in(&home, shell, command_name)?;
        let path = clap_complete::generate_to(shell, &mut command, command_name, &out_dir)
            .with_context(|| format!("Failed to write completion file to {}", out_dir.display()))?;
        Ok(Some(path))
    } else {
        clap_complete::generate(shell, &mut command, command_name, &mut std::io::stdout());
        Ok(None)
    }
}

/// Determine the completion directory under the given home directory.
///
/// Uses the user-specific directory when it exists,
/// then a writable global directory,
/// and otherwise creates the user-specific directory.
/// Taking the home directory as an argument keeps the decision testable.
fn shell_completion_dir_in(home: &Path, shell: Shell, name: &str) -> Result<PathBuf> {
    // oh-my-zsh loads completions from a custom "plugin", which then has to be enabled in .zshrc
    if shell == Shell::Zsh {
        let omz_plugins = home.join(".oh-my-zsh/custom/plugins");
        if omz_plugins.exists() {
            let plugin_dir = omz_plugins.join(name);
            std::fs::create_dir_all(&plugin_dir)?;
            return Ok(plugin_dir);
        }
    }

    let user_dir = match shell {
        Shell::PowerShell => {
            if cfg!(windows) {
                home.join(r"Documents\PowerShell\completions")
            } else {
                home.join(".config/powershell/completions")
            }
        }
        Shell::Bash => home.join(".bash_completion.d"),
        Shell::Elvish => home.join(".elvish"),
        Shell::Fish => home.join(".config/fish/completions"),
        Shell::Zsh => home.join(".zsh/completions"),
        _ => anyhow::bail!("Unsupported shell"),
    };

    if user_dir.exists() {
        return Ok(user_dir);
    }

    let global_dir = match shell {
        Shell::Bash => Some(PathBuf::from("/etc/bash_completion.d")),
        Shell::Fish => Some(PathBuf::from("/usr/share/fish/completions")),
        Shell::Zsh => Some(PathBuf::from("/usr/share/zsh/site-functions")),
        _ => None,
    };

    if let Some(global_dir) = global_dir
        && global_dir.exists()
        && is_directory_writable(&global_dir)
    {
        return Ok(global_dir);
    }

    std::fs::create_dir_all(&user_dir)?;
    Ok(user_dir)
}

/// Return whether the current process can create a file inside `directory`.
fn is_directory_writable(directory: &Path) -> bool {
    let probe = directory.join(format!(".completion-write-probe-{}", std::process::id()));
    std::fs::OpenOptions::new()
        .write(true)
        .create_new(true)
        .open(&probe)
        .is_ok_and(|file| {
            drop(file);
            let _ = std::fs::remove_file(&probe);
            true
        })
}

#[cfg(test)]
mod test_shell_completion_dir {
    use super::*;
    use tempfile::TempDir;

    /// Temporary home directory standing in for the user's own.
    fn home() -> TempDir {
        TempDir::new().expect("temporary directory")
    }

    #[test]
    fn an_oh_my_zsh_install_gets_a_custom_plugin_directory() {
        let home = home();
        std::fs::create_dir_all(home.path().join(".oh-my-zsh/custom/plugins")).expect("plugins directory");

        let directory = shell_completion_dir_in(home.path(), Shell::Zsh, "playfmt").expect("a directory");

        assert_eq!(directory, home.path().join(".oh-my-zsh/custom/plugins/playfmt"));
        assert!(directory.is_dir(), "the plugin directory should be created");
    }

    #[test]
    fn oh_my_zsh_handling_only_applies_to_zsh() {
        let home = home();
        std::fs::create_dir_all(home.path().join(".oh-my-zsh/custom/plugins")).expect("plugins directory");
        let expected = home.path().join(".config/fish/completions");
        std::fs::create_dir_all(&expected).expect("fish directory");

        let directory = shell_completion_dir_in(home.path(), Shell::Fish, "playfmt").expect("a directory");

        assert_eq!(directory, expected);
    }

    #[test]
    fn an_existing_user_directory_is_used_as_it_is() {
        let home = home();
        let expected = home.path().join(".bash_completion.d");
        std::fs::create_dir_all(&expected).expect("bash directory");

        let directory = shell_completion_dir_in(home.path(), Shell::Bash, "playfmt").expect("a directory");

        assert_eq!(directory, expected);
    }

    #[test]
    fn a_missing_directory_is_created_for_the_user() {
        let home = home();
        let expected = if cfg!(windows) {
            home.path().join(r"Documents\PowerShell\completions")
        } else {
            home.path().join(".config/powershell/completions")
        };

        let directory = shell_completion_dir_in(home.path(), Shell::PowerShell, "playfmt").expect("a directory");

        assert_eq!(directory, expected);
        assert!(directory.is_dir(), "the directory should be created");
    }

    #[cfg(unix)]
    #[test]
    fn a_missing_zsh_directory_falls_back_to_a_writable_directory() {
        let home = home();

        let directory = shell_completion_dir_in(home.path(), Shell::Zsh, "playfmt").expect("a directory");

        assert!(
            is_directory_writable(&directory),
            "chosen completion directory must be writable: {}",
            directory.display()
        );
        if !is_directory_writable(Path::new("/usr/share/zsh/site-functions")) {
            assert_eq!(directory, home.path().join(".zsh/completions"));
            assert!(directory.is_dir());
        }
    }
}
