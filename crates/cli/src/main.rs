//! The `playfmt` binary: parses the command line, prints the formatted playlist, and saves it to a file.

mod cli;

use std::io::Write;
use std::path::{Path, PathBuf};

use anyhow::{Context, Result};
use clap::{CommandFactory, Parser};
use log::LevelFilter;

use crate::cli::{Args, CliConfig, FormattingStyle, Level};

use playlist_formatter::completion::generate_shell_completion;
use playlist_formatter::config::UserConfig;
use playlist_formatter::playlist::{Playlist, SaveOptions};

/// Parse the arguments, then print the shell completion or read, print, and save the playlist.
fn main() -> Result<()> {
    let args = Args::parse();
    init_logger(args.log.as_ref());
    if let Some(shell) = args.completion {
        if let Some(path) = generate_shell_completion(shell, Args::command(), args.install, env!("CARGO_BIN_NAME"))? {
            println!("Completion file generated to: {}", path.display());
        }
        return Ok(());
    }
    let input_file = args.file.as_deref().context("Playlist file is required")?;
    let absolute_input_path = parse_input_path(input_file)?;
    let config = CliConfig::from_args(args, UserConfig::load()?);
    let playlist = Playlist::new(&absolute_input_path)?;

    if config.style == FormattingStyle::Pretty {
        playlist.print_info();
    }
    if !config.quiet {
        match &config.style {
            FormattingStyle::Basic => playlist.print_simple_playlist(),
            FormattingStyle::Numbered => playlist.print_numbered_playlist(),
            FormattingStyle::Pretty => playlist.print_pretty_playlist(),
        }
    }
    if config.save {
        playlist.save_to_file(&SaveOptions {
            path: config.output_path,
            save_dir: config.save_dir,
            use_default_dir: config.default,
            overwrite: config.force,
            format: config.output_format,
        })?;
    }

    Ok(())
}

/// Initialize the logger, printing info messages without a level prefix.
fn init_logger(log_level: Option<&Level>) {
    // Get logging level to use
    let log_level_filter = log_level.map_or(LevelFilter::Info, cli::Level::to_log_filter);
    // Init logger with timestamps
    env_logger::Builder::new()
        .format(|formatter, record| match record.level() {
            log::Level::Info => {
                writeln!(formatter, "{}", record.args())
            }
            _ => {
                writeln!(formatter, "[{}]: {}", record.level(), record.args())
            }
        })
        .filter(None, log_level_filter)
        .init();

    log::debug!("Using log level: {log_level_filter}");
}

/// Check that the playlist file exists and return its absolute path.
fn parse_input_path(input: &Path) -> Result<PathBuf> {
    if input.as_os_str().is_empty() {
        anyhow::bail!("Empty input file");
    }
    let filepath = input;
    if !filepath.is_file() {
        anyhow::bail!(
            "File does not exist or is not accessible: '{}'",
            dunce::simplified(filepath).display()
        );
    }
    let absolute_input_path = dunce::canonicalize(filepath)?;
    log::info!("Playlist file: {}", absolute_input_path.display());
    Ok(absolute_input_path)
}
