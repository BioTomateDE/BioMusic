use crate::AddArgs;
use crate::AddResource;
use crate::BioMusic;
use crate::decl::Resource;
use crate::decl::artist::Artist;
use crate::decl::artist::ArtistDecl;
use crate::decl::game::GameDecl;
use crate::decl::song::SongDecl;
use crate::decl::song::SongSource;
use crate::decl::validate_resource;
use crate::ident::Ident;
use crate::ident::IdentParseError;
use crate::io::write_toml_file;
use crate::print_error;
use crate::youtube::domain::is_youtube_domain;
use crate::youtube::fetchmeta::VideoMetadata;
use crate::youtube::fetchmeta::fetch_video_metadata;
use crate::youtube::id::YoutubeID;
use anyhow::Context;
use std::collections::BTreeMap;
use std::io::Write;
use std::io::stdin;
use std::io::stdout;

pub fn add_resource(args: AddArgs, music: &mut BioMusic) -> anyhow::Result<()> {
    // only interactive cli for now
    match args.resource {
        AddResource::Song => add_song(music, args.offline),
        AddResource::Artist => add_artist(music),
        AddResource::Game => add_game(music),
    }
}

fn add_game(music: &mut BioMusic) -> anyhow::Result<()> {
    let ident: Ident = clinput("Game identifier", |s| {
        let ident = Ident::try_from(s)?;
        if music.games.contains_key(&ident) {
            anyhow::bail!("Game with identifer `{ident}` already exists");
        }
        Ok(ident)
    });
    let name: String = clinput("Game name", Ok);

    let game = GameDecl { name };

    // sync to disk
    write_toml_file(&game, &ident, &music.root_dir_path).context("Could not save created game")?;

    // sync to struct cuz yeah
    _ = music.games.insert(ident, game);

    Ok(())
}

fn add_artist(music: &mut BioMusic) -> anyhow::Result<()> {
    let ident: Ident = clinput("Artist identifier", |s| {
        let ident = Ident::try_from(s)?;
        if music.artists.contains_key(&ident) {
            anyhow::bail!("Artist with identifer `{ident}` already exists");
        }
        Ok(ident)
    });
    let name: String = clinput("Artist name", Ok);

    let artist = ArtistDecl::new(name);
    create_artist(ident, artist, music)
}

fn create_artist(ident: Ident, artist: ArtistDecl, music: &mut BioMusic) -> anyhow::Result<()> {
    // sync to disk
    write_toml_file(&artist, &ident, &music.root_dir_path).context("Could not save created artist")?;

    // alrighty now do #stuff
    for (song_ident, song) in &mut music.songs {
        let mut sync = concrete_powder(&mut song.artist, &ident, &artist.name);
        for feat_artist in &mut song.feat.0 {
            sync |= concrete_powder(feat_artist, &ident, &artist.name);
        }
        if sync {
            println!("Replaced inline declaration artist with reference in song {song_ident}");
            write_toml_file(song, song_ident, &music.root_dir_path).context("Could not update song")?;
        }
    }

    // sync to struct cuz yeah
    _ = music.artists.insert(ident, artist);
    Ok(())
}

fn concrete_powder(artist: &mut Artist, ident: &Ident, name: &str) -> bool {
    let Resource::Decl(decl) = artist else {
        return false;
    };
    let this_name = decl.name.trim();
    let name = name.trim();
    if !this_name.eq_ignore_ascii_case(ident.as_string()) && !this_name.eq_ignore_ascii_case(name) {
        return false;
    }
    // replace inline decl with ref
    *artist = Resource::Ref(ident.clone());
    true
}

fn add_song(music: &mut BioMusic, offline: bool) -> anyhow::Result<()> {
    let youtube_id: YoutubeID = clinput("YouTube source", |s| {
        let id = parse_youtube_id(s)?;
        for (ident, song) in &music.songs {
            if song.source == SongSource::Youtube(id) {
                anyhow::bail!("Song `{ident}` already has this YouTube source");
            }
        }
        Ok(id)
    });

    let title: String;
    #[allow(clippy::needless_late_init)]
    let artist_name: String;

    if offline {
        title = clinput("Song title", Ok);
        warn_existing_songs(&title, music);
        artist_name = clinput("Artist", Ok);
    } else {
        let meta: VideoMetadata = fetch_video_metadata(youtube_id)?;
        let extracted_title = meta.title_trimmed();
        println!("Extracted title: {extracted_title:?}");
        warn_existing_songs(&extracted_title, music);
        let title_override = clinput("Override title (leave blank to keep)", Ok);
        title = if title_override.is_empty() {
            extracted_title
        } else {
            warn_existing_songs(&title_override, music);
            title_override
        };
        let extracted_artist = meta.author_name().to_owned();
        println!("Artist: {extracted_artist:?}");
        let artist_override = clinput("Override artist (leave blank to keep)", Ok);
        artist_name = if artist_override.is_empty() {
            extracted_artist
        } else {
            artist_override
        };
    }

    let mut ident = parse_ident_smart(&title);
    while let Some(song) = music.songs.get(&ident) {
        let SongSource::Youtube(id) = song.source;
        print_error(&anyhow::anyhow!(
            "Song with identifier `{ident}` already exists (YouTube source: `{id}`)"
        ));
        ident = clinput("Song identifier", parse_ident);
    }

    let artist: Artist;
    if let Some(found_artist) = find_artist(&artist_name, &music.artists) {
        let name = music.artists[found_artist].name.clone();
        println!("Found artist declaration `{found_artist}` ({name:?})");
        if clinput_bool("Override artist?", false) {
            artist = parse_artist(artist_name, music)?;
        } else {
            artist = Resource::Ref(found_artist.clone());
        }
    } else {
        artist = parse_artist(artist_name, music)?;
    }

    let source = SongSource::Youtube(youtube_id);
    let song = SongDecl::new(source, title, artist);

    // sync to disk
    write_toml_file(&song, &ident, &music.root_dir_path).context("Could not save created song")?;

    // sync to struct cuz yeah
    _ = music.songs.insert(ident, song);
    Ok(())
}

fn parse_ident(string: String) -> anyhow::Result<Ident> {
    Ident::try_from(string).map_err(IdentParseError::into)
}

fn parse_ident_smart(name: &str) -> Ident {
    let Some(ident) = string_to_ident(name) else {
        return clinput("Identifier", parse_ident);
    };
    println!("Identifier: {ident}");
    let ident_override = clinput("Override identifier (keep blank to keep)", |s| {
        if s.is_empty() {
            Ok(None)
        } else {
            parse_ident(s).map(Some)
        }
    });
    ident_override.unwrap_or(ident)
}

fn parse_artist(name: String, music: &mut BioMusic) -> anyhow::Result<Artist> {
    if clinput_bool("Keep artist inline?", false) {
        return Ok(Artist::Decl(ArtistDecl::new(name)));
    }
    loop {
        let ident: Ident = clinput("Artist identifier", parse_ident);
        let Err(e) = validate_resource::<ArtistDecl>(&ident, &music.root_dir_path) else {
            return Ok(Artist::Ref(ident));
        };
        print_error(&e);
        if clinput_bool("Create missing artist?", false) {
            create_artist(ident.clone(), ArtistDecl::new(name), music)?;
            return Ok(Artist::Ref(ident));
        }
    }
}

#[expect(clippy::needless_pass_by_value)]
fn parse_youtube_id(string: String) -> anyhow::Result<YoutubeID> {
    if let Ok(id) = YoutubeID::try_from(string.as_str()) {
        return Ok(id);
    }
    let Ok(url) = url::Url::parse(&string) else {
        anyhow::bail!("Provide a YouTube ID or an URL");
    };
    let Some(domain) = url.domain() else {
        anyhow::bail!("Missing domain in URL")
    };
    anyhow::ensure!(is_youtube_domain(domain), "Domain is not YouTube");
    if url.path().starts_with("/watch") {
        let Some((_, id)) = url.query_pairs().find(|x| x.0 == "v") else {
            anyhow::bail!("Missing v paramater for watch page");
        };
        let id: YoutubeID = id.parse().context("Invalid ID in v parameter")?;
        return Ok(id);
    }
    url.path()
        .trim_prefix('/')
        .parse::<YoutubeID>()
        .context("Invalid YouTube URL")
}

fn clinput<T>(prompt: &'static str, f: impl Fn(String) -> anyhow::Result<T>) -> T {
    loop {
        print!("{prompt}: ");
        stdout().flush().expect("failed to flush stdout");
        let mut buf = String::new();
        let _: usize = stdin().read_line(&mut buf).expect("failed to read from stdin");
        let buf = buf.trim().to_owned();
        match f(buf) {
            Ok(x) => return x,
            Err(e) => crate::print_error(&e),
        }
    }
}

fn clinput_bool(prompt: &'static str, default: bool) -> bool {
    const DEFAULT_YES: &str = "[Y/n]";
    const DEFAULT_NO: &str = "[y/N]";
    let yesno = if default { DEFAULT_YES } else { DEFAULT_NO };
    loop {
        print!("{prompt} {yesno} ");
        stdout().flush().expect("failed to flush stdout");
        let mut buf = String::new();
        let _: usize = stdin().read_line(&mut buf).expect("failed to read from stdin");
        let buf = buf.trim();
        match buf {
            "" => return default,
            "Y" | "y" => return true,
            "N" | "n" => return false,
            _ => {}
        }
    }
}

fn string_to_ident(string: &str) -> Option<Ident> {
    let mut string = string.replace(char::is_whitespace, "-");
    string.make_ascii_lowercase();
    string.retain(Ident::validate_char);
    if string.starts_with('-') {
        _ = string.remove(0);
    }
    if string.ends_with('-') {
        _ = string.remove(string.len() - 1);
    }
    string = string.replace("--", "-");
    if string.is_empty() {
        None
    } else {
        Some(Ident::try_from(string).unwrap())
    }
}

fn find_artist<'a>(name: &str, artists: &'a BTreeMap<Ident, ArtistDecl>) -> Option<&'a Ident> {
    let name = name.trim();
    let maybe_ident = string_to_ident(name);
    for (ident, artist) in artists {
        if let Some(id) = &maybe_ident {
            if id == ident {
                return Some(ident);
            }
        } else if ident.as_string().eq_ignore_ascii_case(name) {
            return Some(ident);
        }
        if name.eq_ignore_ascii_case(&artist.name) {
            return Some(ident);
        }
        for aka in &artist.aka.0 {
            if name.eq_ignore_ascii_case(aka) {
                return Some(ident);
            }
        }
    }
    None
}

fn warn_existing_songs(title: &str, music: &BioMusic) {
    use std::fmt::Write;
    const MAX_EXAMPLES: usize = 3;

    let mut songs: Vec<&Ident> = Vec::new();
    for (ident, song) in &music.songs {
        if song.title.eq_ignore_ascii_case(title) {
            songs.push(ident);
        }
    }
    if songs.is_empty() {
        return;
    }

    let count = songs.len();
    let english = if count == 1 {
        "is already a song".to_owned()
    } else {
        format!("are already {count} songs")
    };

    let mut buf = String::new();
    if count > MAX_EXAMPLES {
        for i in &songs[..MAX_EXAMPLES] {
            buf.push_str(i.as_string());
            buf.push_str(", ");
        }
        _ = write!(buf, " and {} more", count - MAX_EXAMPLES);
    } else {
        for i in &songs[..count - 1] {
            buf.push_str(i.as_string());
            buf.push_str(", ");
        }
        if count > 1 {
            buf.push_str(" and ");
        }
        buf.push_str(songs[count - 1].as_string());
    }
    eprintln!("\x1B[33mWarning: There {english} called {title:?}: {buf}\x1B[0m");
}
