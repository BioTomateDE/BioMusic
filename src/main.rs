mod add;
mod cache;
mod clinput;
mod decl;
mod download;
mod ident;
mod io;
mod list;
mod normalize_audio;
mod validate;
mod youtube;

use crate::cache::CacheRegistry;
use crate::decl::artist::ArtistDecl;
use crate::decl::game::GameDecl;
use crate::decl::song::SongDecl;
use crate::ident::Ident;
use anyhow::Context;
use clap::Parser;
use clap::Subcommand;
use std::collections::BTreeMap;
use std::path::PathBuf;

#[derive(Debug, Parser)]
struct Args {
    /// Biomusic instance directory; defaults to ~/.biomusic
    #[arg(long, short)]
    dir: Option<PathBuf>,

    #[command(subcommand)]
    command: Command,
}

#[derive(Debug, Subcommand)]
enum Command {
    /// Format the TOML files
    Format,

    /// Validates references in the TOML
    Validate,

    /// Download missing audio files
    Download,

    /// Clear cached downloads
    Clear,

    /// Add a new song or other resource
    Add(AddArgs),
}

#[derive(Debug, Parser)]
struct AddArgs {
    #[command(subcommand)]
    resource: AddResource,

    /// Do not fetch Youtube metadata
    #[arg(long)]
    offline: bool,
}

#[derive(Debug, Subcommand)]
enum AddResource {
    Song,
    Artist,
    Game,
}

#[derive(Debug, Clone, PartialEq)]
struct BioMusic {
    root_dir_path: PathBuf,
    games: BTreeMap<Ident, GameDecl>,
    artists: BTreeMap<Ident, ArtistDecl>,
    songs: BTreeMap<Ident, SongDecl>,
}

impl BioMusic {
    fn read_dir(root_dir_path: PathBuf) -> anyhow::Result<Self> {
        let root = &root_dir_path;
        let games = io::read_toml_dir(root)?;
        let artists = io::read_toml_dir(root)?;
        let songs = io::read_toml_dir(root)?;
        Ok(Self {
            root_dir_path,
            games,
            artists,
            songs,
        })
    }

    fn write_dir(&self) -> anyhow::Result<()> {
        let mut cache = CacheRegistry::lock(&self.root_dir_path)?;

        let root = &self.root_dir_path;
        io::write_toml_dir(&self.games, root)?;
        io::write_toml_dir(&self.artists, root)?;
        io::write_toml_dir(&self.songs, root)?;

        // Update cached mtimes so that formatting doesn't invalidate the caches.
        // NOTE: This is only fine for formatting, not if it was modified.
        for song_ident in self.songs.keys() {
            cache.update::<SongDecl>(song_ident.clone())?;
        }
        for artist_ident in self.artists.keys() {
            cache.update::<ArtistDecl>(artist_ident.clone())?;
        }
        cache.sync_to_file()?;

        Ok(())
    }
}

fn report_error(error: &anyhow::Error) -> String {
    let mut buffer = format!("\x1B[31m{error}\x1B[0m");
    for e in error.chain().skip(1) {
        buffer += "\n\x1B[31m>\x1B[0m ";
        buffer += &e.to_string();
    }
    buffer
}

fn print_error(error: &anyhow::Error) {
    eprintln!("\x1B[31;1mError:\x1B[0m {}", report_error(error));
}

fn main() {
    let args = Args::parse();
    if let Err(e) = those_who_snow(args) {
        print_error(&e);
        std::process::exit(1);
    }
}

fn those_who_snow(args: Args) -> anyhow::Result<()> {
    let root = if let Some(dir) = args.dir {
        dir
    } else {
        let home = std::env::home_dir().context("failed to get home dir")?;
        home.join(".biomusic")
    };
    anyhow::ensure!(root.is_dir(), "instance dir missing");

    let mut music = BioMusic::read_dir(root)?;

    match args.command {
        Command::Format => {
            music.write_dir().context("could not format toml files")?;
            println!("Formatted!");
        }
        Command::Validate => {
            crate::validate::validate(&music)?;
            println!("Everything is valid! Good puppy.");
        }
        Command::Add(subargs) => {
            add::add_resource(subargs, &mut music)?;
        }
        Command::Download => {
            download::download_missing(&music)?;
            println!("Downloads complete!");
        }
        Command::Clear => {
            let dir = cachedir()?;
            std::fs::remove_dir_all(dir).context("failed to remove cache dir")?;
            println!("Cache cleared!");
        }
    }

    Ok(())
}

// TODO: make this work for non unix systems?
fn cachedir() -> anyhow::Result<PathBuf> {
    let home = std::env::home_dir().context("failed to get home dir")?;
    let dir = home.join(".cache");
    anyhow::ensure!(dir.is_dir(), "missing ~/.cache dir");
    let dir = dir.join("biomusic");
    io::ensure_dir(&dir)?;
    Ok(dir)
}

fn songdir() -> anyhow::Result<PathBuf> {
    let home = std::env::home_dir().context("failed to get home dir")?;
    let dir = home.join(".local/share");
    anyhow::ensure!(dir.is_dir(), "missing ~/.local/share dir");
    let dir = dir.join("biomusic");
    io::ensure_dir(&dir)?;
    Ok(dir)
}
