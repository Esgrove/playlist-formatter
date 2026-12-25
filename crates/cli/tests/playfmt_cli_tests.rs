//! Command line tests that run the `playfmt` binary.
//!
//! Each test runs the binary with a temporary home directory and config file,
//! so the user's own config, Dropbox directory, and shell completion directories are never read or written.

use std::fs;
use std::path::{Path, PathBuf};
use std::process::{Command, Output};
use std::sync::LazyLock;

use cli_tools_common::test_support::TempTree;

/// Path to the playlist fixtures in the tests of the core crate.
static TEST_FILES_DIR: LazyLock<PathBuf> =
    LazyLock::new(|| PathBuf::from(env!("CARGO_MANIFEST_DIR")).join("../core/tests/files"));

/// Track lines of the `serato.csv` fixture in the basic format.
const SERATO_CSV_TRACKS: [&str; 4] = [
    "DJ Esgrove - Linko 2018.04.07",
    "DJ Esgrove - Pastor 2017.10.14 #1",
    "RUFF CUT DJs - Merikerho Terrace 2018.05.19 #1",
    "DJ Esgrove - Farang 2020.03.07 #02",
];

/// Isolated environment for running `playfmt`: a temporary home directory with a config file and a save directory.
struct TestEnv {
    home: TempTree,
}

impl TestEnv {
    /// Create an environment whose config file saves playlists to the `saved` directory.
    fn new() -> Self {
        let env = Self {
            home: TempTree::with_entries(&["saved/"]),
        };
        env.write_config(&format!("save_dir = {:?}\n", env.save_dir().display().to_string()));
        env
    }

    /// Directory the config file saves playlists to.
    fn save_dir(&self) -> PathBuf {
        self.home.join("saved")
    }

    /// Path of the config file.
    fn config_path(&self) -> PathBuf {
        self.home.join("playfmt.toml")
    }

    /// Replace the config file content.
    fn write_config(&self, content: &str) {
        self.home.file_with("playfmt.toml", content);
    }

    /// Run `playfmt` with the given arguments.
    fn run(&self, arguments: &[&str]) -> Output {
        Command::new(env!("CARGO_BIN_EXE_playfmt"))
            .args(arguments)
            .env("NO_COLOR", "1")
            .env("HOME", self.home.path())
            .env("USERPROFILE", self.home.path())
            .env("PLAYFMT_CONFIG", self.config_path())
            .output()
            .expect("run playfmt")
    }
}

/// Get the path of a fixture file as a string argument.
fn fixture(name: &str) -> String {
    TEST_FILES_DIR.join(name).display().to_string()
}

/// Get the standard output as text.
fn stdout(output: &Output) -> String {
    String::from_utf8_lossy(&output.stdout).to_string()
}

/// Get the standard error as text.
fn stderr(output: &Output) -> String {
    String::from_utf8_lossy(&output.stderr).to_string()
}

/// Assert that the command succeeded, showing its output when it did not.
fn assert_success(output: &Output) {
    assert!(
        output.status.success(),
        "playfmt failed with {}\nstdout:\n{}\nstderr:\n{}",
        output.status,
        stdout(output),
        stderr(output)
    );
}

/// Get the names of the files in a directory.
fn file_names(directory: &Path) -> Vec<String> {
    let mut names: Vec<String> = fs::read_dir(directory)
        .expect("read directory")
        .map(|entry| {
            entry
                .expect("directory entry")
                .file_name()
                .to_string_lossy()
                .to_string()
        })
        .collect();
    names.sort();
    names
}

#[test]
fn basic_output_lists_the_tracks() {
    let env = TestEnv::new();
    let output = env.run(&["--basic", &fixture("serato.csv")]);
    assert_success(&output);
    assert_eq!(stdout(&output).lines().collect::<Vec<_>>(), SERATO_CSV_TRACKS);
}

#[test]
fn total_option_scales_the_play_times() {
    let env = TestEnv::new();
    let output = env.run(&["--total", "2h", &fixture("serato.csv")]);
    assert_success(&output);
    let text = stdout(&output);
    assert!(text.contains("Total duration: 2:00:00"), "{text}");

    for arguments in [["2:00", "serato.csv"], ["2h", "rekordbox.txt"]] {
        let output = env.run(&["--total", arguments[0], &fixture(arguments[1])]);
        assert!(!output.status.success(), "{arguments:?}");
    }
}

#[test]
fn numbered_output_numbers_the_tracks() {
    let env = TestEnv::new();
    let output = env.run(&["--numbered", &fixture("serato.csv")]);
    assert_success(&output);
    let expected: Vec<String> = SERATO_CSV_TRACKS
        .iter()
        .enumerate()
        .map(|(index, track)| format!("{}: {track}", index + 1))
        .collect();
    assert_eq!(stdout(&output).lines().collect::<Vec<_>>(), expected);
}

#[test]
fn pretty_output_has_the_playlist_info_and_table() {
    let env = TestEnv::new();
    let output = env.run(&[&fixture("serato.csv")]);
    assert_success(&output);
    let text = stdout(&output);
    assert!(text.contains("Playlist: Serato 30.3.2023"), "{text}");
    assert!(text.contains("Tracks: 4, Total duration: 4:37"), "{text}");
    assert!(text.contains("PLAYTIME"), "{text}");
    assert!(text.contains("Merikerho Terrace 2018.05.19 #1"), "{text}");
}

#[test]
fn save_writes_each_output_format_to_the_configured_directory() {
    let env = TestEnv::new();
    for format in ["txt", "csv", "xlsx"] {
        assert_success(&env.run(&["--quiet", "--save", "--type", format, &fixture("serato.csv")]));
    }
    assert_eq!(
        file_names(&env.save_dir()),
        ["Serato 30.3.2023.csv", "Serato 30.3.2023.txt", "Serato 30.3.2023.xlsx"]
    );
    let text = fs::read_to_string(env.save_dir().join("Serato 30.3.2023.txt")).expect("saved TXT");
    assert_eq!(text.lines().collect::<Vec<_>>(), SERATO_CSV_TRACKS);
}

#[test]
fn config_output_format_is_used_without_type() {
    let env = TestEnv::new();
    env.write_config(&format!(
        "save_dir = {:?}\noutput_format = \"csv\"\n",
        env.save_dir().display().to_string()
    ));
    // The playlist file goes first, since --save would take a following value as the output file
    assert_success(&env.run(&[&fixture("serato.csv"), "--quiet", "--save"]));
    assert_eq!(file_names(&env.save_dir()), ["Serato 30.3.2023.csv"]);
}

#[test]
fn output_path_saves_to_that_file() {
    let env = TestEnv::new();
    let output_file = env.home.join("mix.csv");
    let output = env.run(&["--quiet", &fixture("serato.csv"), &output_file.display().to_string()]);
    assert_success(&output);
    assert!(output_file.is_file());
    assert_eq!(file_names(&env.save_dir()).len(), 0);
}

#[test]
fn existing_output_file_needs_force() {
    let env = TestEnv::new();
    let arguments = ["--quiet", "--save", "--type", "txt", &fixture("serato.csv")];
    assert_success(&env.run(&arguments));
    let saved = env.save_dir().join("Serato 30.3.2023.txt");
    fs::write(&saved, "edited").expect("edit saved file");

    let output = env.run(&arguments);
    assert!(!output.status.success());
    assert!(stderr(&output).contains("--force"), "{}", stderr(&output));
    assert_eq!(fs::read_to_string(&saved).expect("saved file"), "edited");

    let mut forced = arguments.to_vec();
    forced.push("--force");
    assert_success(&env.run(&forced));
    assert_ne!(fs::read_to_string(&saved).expect("saved file"), "edited");
}

#[test]
fn missing_playlist_file_fails() {
    let env = TestEnv::new();
    let output = env.run(&[&fixture("missing.csv")]);
    assert!(!output.status.success());
    assert!(stderr(&output).contains("does not exist"), "{}", stderr(&output));
}

#[test]
fn directory_as_the_playlist_file_fails() {
    let env = TestEnv::new();
    let output = env.run(&[&env.save_dir().display().to_string()]);
    assert!(!output.status.success());
    assert!(stderr(&output).contains("Not a file"), "{}", stderr(&output));
}

#[test]
fn unsupported_playlist_extension_fails() {
    let env = TestEnv::new();
    let playlist = env.home.file_with("playlist.mp3", "not a playlist");
    let output = env.run(&[&playlist.display().to_string()]);
    assert!(!output.status.success());
    assert!(
        stderr(&output).contains("Unsupported file format"),
        "{}",
        stderr(&output)
    );
}

#[test]
fn invalid_config_file_fails_with_its_path() {
    let env = TestEnv::new();
    env.write_config("unknown_key = true\n");
    let output = env.run(&[&fixture("serato.csv")]);
    assert!(!output.status.success());
    assert!(stderr(&output).contains("playfmt.toml"), "{}", stderr(&output));
}

#[test]
fn version_has_the_package_version_and_build_metadata() {
    let env = TestEnv::new();
    let output = env.run(&["--version"]);
    assert_success(&output);
    let text = stdout(&output);
    let parts: Vec<&str> = text.split_whitespace().collect();
    // The program name, version, build time, git branch, and git commit
    assert_eq!(parts.len(), 5, "{text}");
    assert_eq!(parts[..2], ["playfmt", env!("CARGO_PKG_VERSION")]);
}

#[test]
fn completion_prints_the_script() {
    let env = TestEnv::new();
    let output = env.run(&["--completion", "zsh"]);
    assert_success(&output);
    assert!(stdout(&output).starts_with("#compdef playfmt"), "{}", stdout(&output));
}

#[test]
#[cfg_attr(
    windows,
    ignore = "the home directory cannot be redirected on Windows, so the test would write to the real one"
)]
fn completion_install_writes_to_the_home_directory() {
    let env = TestEnv::new();
    let output = env.run(&["--completion", "fish", "--install"]);
    assert_success(&output);
    assert!(env.home.join(".config/fish/completions/playfmt.fish").is_file());
}
