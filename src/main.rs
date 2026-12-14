use std::path::PathBuf;
use std::process::ExitCode;
use std::sync::Arc;
use std::time::Duration;

use anyhow::{Context, Result, bail};
use clap::{Parser, Subcommand};
use ratatheme::application::Application;
use ratatheme::config::Config;
use ratatheme::preview::Previews;
use ratatheme::store::Store;
use ratatheme::targets::{self, SystemCommands, Target};
use ratatheme::theme::Theme;
use ratatui::crossterm::event::{self, Event};

/// Edit colour themes in the terminal and sync them to Rex, Ghostty, Neovim and bat.
///
/// With no command, opens the editor on the theme store.
#[derive(Parser)]
#[command(version)]
struct Arguments {
    /// The configuration file [default: ~/.config/ratatheme/config.toml]
    #[arg(long, global = true)]
    config: Option<PathBuf>,

    /// The theme store, overriding the configuration's
    #[arg(long, global = true)]
    store: Option<PathBuf>,

    #[command(subcommand)]
    command: Option<Command>,
}

#[derive(Subcommand)]
enum Command {
    /// List the store's themes
    List,
    /// Write each theme's files for every target and apply them
    Sync {
        /// The themes to sync, by name or file name [default: all of them]
        themes: Vec<String>,
        /// Only these targets, separated by commas: rex, ghostty, neovim, bat
        #[arg(long = "target", value_delimiter = ',', value_parser = parse_target)]
        targets: Vec<Target>,
    },
}

fn parse_target(text: &str) -> Result<Target, String> {
    Target::ALL
        .into_iter()
        .find(|target| target.label().eq_ignore_ascii_case(text))
        .ok_or_else(|| format!("`{text}` is not a target: rex, ghostty, neovim or bat"))
}

fn main() -> ExitCode {
    match run(Arguments::parse()) {
        Ok(code) => code,
        Err(error) => {
            eprintln!("ratatheme: {error:#}");
            ExitCode::FAILURE
        }
    }
}

fn run(arguments: Arguments) -> Result<ExitCode> {
    let home = std::env::var_os("HOME")
        .map(PathBuf::from)
        .context("HOME is not set")?;
    let mut config = Config::load(&home, arguments.config.as_deref())?;
    if let Some(store) = arguments.store {
        config.paths.store = store;
    }
    let store = Store::new(&config.paths.store);
    match arguments.command {
        None => {
            let themes = if store.directory().exists() {
                store.load()?
            } else {
                Vec::new()
            };
            edit(config, themes)?;
            Ok(ExitCode::SUCCESS)
        }
        Some(Command::List) => {
            for theme in store.load()? {
                println!(
                    "{}\t{}\t{}",
                    theme.name,
                    theme.appearance.as_str(),
                    store.path_of(&theme).display()
                );
            }
            Ok(ExitCode::SUCCESS)
        }
        Some(Command::Sync { themes, targets }) => {
            let targets = if targets.is_empty() {
                config.targets.clone()
            } else {
                targets
            };
            let chosen = choose(&store, &themes)?;
            let mut failed = false;
            for theme in &chosen {
                println!("{}", theme.name);
                for report in targets::sync(theme, &config.paths, &targets, &SystemCommands) {
                    match report.outcome {
                        Ok(text) => println!("  {}: {text}", report.target.label()),
                        Err(error) => {
                            failed = true;
                            println!("  {} failed: {error}", report.target.label());
                        }
                    }
                }
            }
            Ok(if failed {
                ExitCode::FAILURE
            } else {
                ExitCode::SUCCESS
            })
        }
    }
}

/// The themes `names` picks out of the store, by name or slug; all of them
/// when `names` is empty.
fn choose(store: &Store, names: &[String]) -> Result<Vec<Theme>> {
    let all = store.load()?;
    if all.is_empty() {
        bail!("{} holds no theme", store.directory().display());
    }
    if names.is_empty() {
        return Ok(all);
    }
    names
        .iter()
        .map(|name| {
            all.iter()
                .find(|theme| theme.name == *name || theme.slug() == *name)
                .cloned()
                .with_context(|| {
                    format!("no theme named {name} in {}", store.directory().display())
                })
        })
        .collect()
}

fn edit(config: Config, themes: Vec<Theme>) -> Result<()> {
    let mut application = Application::new(config, themes, Arc::new(SystemCommands));
    let mut previews = Previews::default();
    let mut terminal = ratatui::init();
    let result = (|| -> Result<()> {
        while !application.should_quit() {
            terminal.draw(|frame| ratatheme::ui::draw(frame, &application, &mut previews))?;
            if event::poll(Duration::from_millis(100))?
                && let Event::Key(key) = event::read()?
            {
                application.handle_key(key);
            }
            application.tick();
        }
        // A sync writes files: let it finish rather than cut it short.
        application.wait_for_sync(Duration::from_secs(30));
        Ok(())
    })();
    ratatui::restore();
    result
}
