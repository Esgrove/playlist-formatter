//! The `playfmt` binary: parses the command line, prints the formatted playlist, and saves it to a file.

mod cli;

use std::io::Write;
use std::path::{Path, PathBuf};
use std::process::ExitCode;

use anyhow::{Context, Result};
use clap::{CommandFactory, Parser};
use cli_tools_common::{generate_shell_completion, init_colors, print_error, resolve_required_input_path};
use colored::Colorize;
use log::LevelFilter;

use playlist_formatter::config::UserConfig;
use playlist_formatter::playlist::Playlist;
use playlist_formatter::utils::formatted_duration;
use playlist_formatter::write::{OutputFileExistsError, SaveOptions};

use crate::cli::{Args, CliConfig, FormattingStyle, Level};

/// Parse the arguments and run the command, printing an error with its causes on one line.
fn main() -> ExitCode {
    let args = Args::parse();
    init_colors();
    init_logger(args.log.as_ref());
    match run(args) {
        Ok(()) => ExitCode::SUCCESS,
        Err(error) => {
            print_error!("{error:#}");
            ExitCode::FAILURE
        }
    }
}

/// Print or install the shell completion, or read, print, and save the playlist.
fn run(args: Args) -> Result<()> {
    if let Some(shell) = args.completion {
        return generate_shell_completion(shell, Args::command(), args.install, true, env!("CARGO_BIN_NAME"));
    }
    let input_file = args.file.as_deref().context("Playlist file is required")?;
    let absolute_input_path = resolve_playlist_file(input_file)?;
    let config = CliConfig::from_args(args, UserConfig::load()?);
    let mut playlist = Playlist::new(&absolute_input_path)?;
    if let Some(total) = config.total {
        playlist.scale_play_times(total)?;
    }

    if config.style == FormattingStyle::Pretty {
        print_info(&playlist);
    }
    if !config.quiet {
        let text = match &config.style {
            FormattingStyle::Basic => playlist.format_simple_playlist(),
            FormattingStyle::Numbered => playlist.format_numbered_playlist(),
            FormattingStyle::Pretty => playlist.format_pretty_playlist(),
        };
        if !text.is_empty() {
            println!("{text}");
        }
    }
    if config.save {
        let saved = playlist.save_to_file(&SaveOptions {
            path: config.output_path,
            save_dir: config.save_dir,
            use_default_dir: config.default,
            overwrite: config.force,
            format: config.output_format,
        });
        if let Err(error) = saved {
            if error.is::<OutputFileExistsError>() {
                anyhow::bail!("{error}. Use the --force option to overwrite it");
            }
            return Err(error);
        }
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
fn resolve_playlist_file(input: &Path) -> Result<PathBuf> {
    let playlist_file = resolve_required_input_path(input)?;
    if !playlist_file.is_file() {
        anyhow::bail!("Not a file: '{}'", playlist_file.display());
    }
    log::info!("Playlist file: {}", playlist_file.display());
    Ok(playlist_file)
}

/// Print the playlist name, source, date, and totals.
fn print_info(playlist: &Playlist) {
    println!("Playlist: {}", playlist.name.green());
    println!("Filepath: {}", playlist.file.display());
    println!(
        "Format: {}, Type: {}, Date: {}",
        playlist.file_format.to_string().cyan(),
        playlist.playlist_type.to_string().cyan(),
        playlist.date.map_or_else(
            || "None".to_string().yellow(),
            |date| date.strftime("%Y.%m.%d %H:%M").to_string().magenta()
        )
    );
    if let (Some(start), Some(end)) = (playlist.start_time(), playlist.end_time()) {
        println!("Time: {} - {}", start.strftime("%H:%M"), end.strftime("%H:%M"));
    }
    print!("Tracks: {}", playlist.tracks.len());
    if let Some(total) = playlist.total_duration() {
        print!(", Total duration: {}", formatted_duration(total));
    }
    if let Some(average) = playlist.average_duration() {
        print!(" (avg. {} per track)", formatted_duration(average));
    }
    println!("\n");
}
