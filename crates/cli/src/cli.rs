//! Command line arguments of `playfmt`,
//! and the run settings combined from them and the user config file.

use std::ffi::OsStr;
use std::path::{Path, PathBuf};
use std::str::FromStr;

use clap::Parser;
use clap_complete::Shell;
use jiff::SignedDuration;
use strum_macros::Display;

use playlist_formatter::config::UserConfig;
use playlist_formatter::types::OutputFormat;
use playlist_formatter::utils;

/// DJ playlist formatting utility
#[derive(Parser)]
#[command(
    author,
    version = env!("VERSION_INFO"),
    about,
    long_about = "DJ playlist formatting utility. Reads raw playlist files and creates a nicely formatted version.",
    arg_required_else_help = true
)]
pub struct Args {
    /// Playlist file to process
    #[arg(required_unless_present = "completion")]
    pub file: Option<PathBuf>,

    /// Optional output path to save playlist to
    output: Option<String>,

    /// Log level
    #[arg(value_enum, short, long, value_name = "LEVEL")]
    pub log: Option<Level>,

    /// Output format
    #[arg(value_enum, short = 't', long = "type", value_name = "OUTPUT_FORMAT")]
    pub output_format: Option<OutputFormat>,

    /// Use default save directory
    #[arg(short, long)]
    default: bool,

    /// Overwrite an existing output file
    #[arg(short, long)]
    force: bool,

    /// Use basic print formatting style
    #[arg(short, long, conflicts_with = "numbered")]
    basic: bool,

    /// Use numbered print formatting style
    #[arg(short, long, conflicts_with = "basic")]
    numbered: bool,

    /// Don't print playlist
    #[arg(short, long)]
    quiet: bool,

    /// Save formatted playlist to file
    #[arg(
        short,
        long,
        long_help = "Save formatted playlist to file. This can be a name or path. Empty value will use default path",
        value_name = "OUTPUT_FILE",
        conflicts_with = "output"
    )]
    #[expect(
        clippy::option_option,
        reason = "--save without a value saves to the default path, so the flag and its value are both optional"
    )]
    save: Option<Option<String>>,

    /// Scale the play times to this total time, such as 2:00:00 or 2h
    #[arg(long, value_name = "DURATION", value_parser = parse_total)]
    total: Option<SignedDuration>,

    /// Print the shell completion script, or install it with --install
    #[arg(short = 'c', long, value_enum, value_name = "SHELL")]
    pub completion: Option<Shell>,

    /// Install the shell completion script to the shell's completion directory
    #[arg(short = 'I', long, requires = "completion")]
    pub install: bool,
}

/// Settings for one run, combined from the command line arguments and the user config file.
#[derive(Default, Debug, Clone)]
pub struct CliConfig {
    /// Total time to scale the play times to.
    pub total: Option<SignedDuration>,
    /// Put the output file in the default directory.
    pub default: bool,
    /// Overwrite an existing output file.
    pub force: bool,
    /// Do not print the playlist.
    pub quiet: bool,
    /// Save the formatted playlist to a file.
    pub save: bool,
    /// How to print the playlist.
    pub style: FormattingStyle,
    /// Output file name or path.
    pub output_path: Option<String>,
    /// Default directory for the output file from the user config.
    pub save_dir: Option<PathBuf>,
    /// Output format when the output path has no supported extension.
    pub output_format: OutputFormat,
}

/// Logging level
#[derive(clap::ValueEnum, Clone, Debug, Display)]
pub enum Level {
    Trace,
    Debug,
    Info,
    Warn,
    Error,
}

/// Output formatting style for playlist printing
#[derive(Default, Debug, Clone, PartialEq, Eq, Display)]
pub enum FormattingStyle {
    /// Basic formatting for sharing playlist text online
    Basic,
    /// Basic formatting but with track numbers
    Numbered,
    /// Pretty formatting for human readable formatted CLI output
    #[default]
    Pretty,
}

impl CliConfig {
    /// Create config from command line args and the user config file.
    ///
    /// Command line arguments take precedence over the user config.
    pub fn from_args(args: Args, user_config: UserConfig) -> Self {
        let style = if args.basic {
            FormattingStyle::Basic
        } else if args.numbered {
            FormattingStyle::Numbered
        } else {
            FormattingStyle::default()
        };
        log::debug!("Formatting style: {style}");

        let (save, output_path) = if let Some(save_path) = args.save {
            log::debug!("Save option specified");
            (true, save_path)
        } else if args.output.is_some() {
            log::debug!("Output path specified");
            (true, args.output)
        } else {
            (false, None)
        };

        if let (Some(format), Some(extension_format)) = (
            &args.output_format,
            output_path.as_deref().and_then(extension_output_format),
        ) && *format != extension_format
        {
            log::warn!("Saving as {extension_format} to match the output file extension instead of {format}");
        }

        Self {
            total: args.total,
            force: args.force,
            default: args.default,
            quiet: args.quiet,
            save,
            style,
            output_path,
            save_dir: user_config.save_dir,
            output_format: args.output_format.or(user_config.output_format).unwrap_or_default(),
        }
    }
}

impl Level {
    /// Get the `log` crate level filter for this level.
    pub const fn to_log_filter(&self) -> log::LevelFilter {
        match self {
            Self::Trace => log::LevelFilter::Trace,
            Self::Debug => log::LevelFilter::Debug,
            Self::Info => log::LevelFilter::Info,
            Self::Warn => log::LevelFilter::Warn,
            Self::Error => log::LevelFilter::Error,
        }
    }
}

/// Parse the total time argument.
fn parse_total(value: &str) -> Result<SignedDuration, &'static str> {
    utils::parse_total_duration(value).ok_or("expected a duration such as 2:00:00 or 1h 30min")
}

/// Get the output format that the extension of an output path selects, if it is a supported one.
fn extension_output_format(path: &str) -> Option<OutputFormat> {
    Path::new(path.trim())
        .extension()
        .and_then(OsStr::to_str)
        .and_then(|extension| OutputFormat::from_str(extension).ok())
}

#[cfg(test)]
mod tests {
    use super::*;

    /// Parse the command line arguments after the program name.
    fn parse(arguments: &[&str]) -> Args {
        Args::try_parse_from(std::iter::once("playfmt").chain(arguments.iter().copied())).unwrap()
    }

    #[test]
    fn cli_config_basic() {
        let config = CliConfig::from_args(parse(&["playlist.txt", "--basic"]), UserConfig::default());
        assert_eq!(config.style, FormattingStyle::Basic);
        assert_eq!(config.output_path, None);
        assert!(!config.save);
    }

    #[test]
    fn cli_config_with_output_and_force() {
        let config = CliConfig::from_args(
            parse(&["playlist.txt", "some/path/playlist-2024", "--force"]),
            UserConfig::default(),
        );
        assert!(config.force);
        assert!(config.save);
        assert_eq!(config.output_path, Some("some/path/playlist-2024".into()));
    }

    #[test]
    fn cli_config_with_save() {
        let config = CliConfig::from_args(parse(&["playlist.txt", "--save"]), UserConfig::default());
        assert!(config.save);
        assert_eq!(config.output_path, None);
    }

    #[test]
    fn cli_config_with_save_with_path() {
        let config = CliConfig::from_args(
            parse(&["playlist.txt", "--save", "playlist1.csv"]),
            UserConfig::default(),
        );
        assert!(config.save);
        assert_eq!(config.output_path, Some("playlist1.csv".to_string()));
    }

    #[test]
    fn save_and_output_path_conflict() {
        assert!(Args::try_parse_from(["playfmt", "playlist.txt", "out.csv", "--save", "other.csv"]).is_err());
    }

    #[test]
    fn output_format_defaults_to_xlsx() {
        let config = CliConfig::from_args(parse(&["playlist.txt"]), UserConfig::default());
        assert_eq!(config.output_format, OutputFormat::Xlsx);
        assert_eq!(config.save_dir, None);
    }

    #[test]
    fn user_config_sets_the_defaults() {
        let user_config = UserConfig {
            save_dir: Some(PathBuf::from("/music/playlists")),
            output_format: Some(OutputFormat::Csv),
        };
        let config = CliConfig::from_args(parse(&["playlist.txt"]), user_config);
        assert_eq!(config.output_format, OutputFormat::Csv);
        assert_eq!(config.save_dir, Some(PathBuf::from("/music/playlists")));
    }

    #[test]
    fn command_line_output_format_takes_precedence_over_user_config() {
        let user_config = UserConfig {
            save_dir: None,
            output_format: Some(OutputFormat::Csv),
        };
        let config = CliConfig::from_args(parse(&["playlist.txt", "--type", "txt"]), user_config);
        assert_eq!(config.output_format, OutputFormat::Txt);
    }

    #[test]
    fn completion_does_not_need_a_playlist_file() {
        let args = parse(&["--completion", "zsh", "--install"]);
        assert_eq!(args.completion, Some(Shell::Zsh));
        assert!(args.install);
        assert_eq!(args.file, None);
    }

    #[test]
    fn playlist_file_is_required_without_completion() {
        assert!(Args::try_parse_from(["playfmt", "--basic"]).is_err());
    }

    #[test]
    fn install_requires_completion() {
        assert!(Args::try_parse_from(["playfmt", "playlist.txt", "--install"]).is_err());
    }

    #[test]
    fn extension_selects_the_output_format() {
        assert_eq!(extension_output_format("mix.csv"), Some(OutputFormat::Csv));
        assert_eq!(extension_output_format("dir/mix.XLSX"), Some(OutputFormat::Xlsx));
        assert_eq!(extension_output_format("Mix 30.3.2023"), None);
        assert_eq!(extension_output_format("mix"), None);
    }
}
