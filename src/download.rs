use crate::BioMusic;
use crate::cache::CacheRegistry;
use crate::cachedir;
use crate::decl::Resource;
use crate::decl::artist::ArtistDecl;
use crate::decl::song::SongDecl;
use crate::decl::song::SongSource;
use crate::ident::Ident;
use crate::io::ensure_dir;
use crate::io::listdir;
use crate::songdir;
use crate::youtube::id::YoutubeID;
use anyhow::Context;
use id3::TagLike;
use rayon::iter::IntoParallelIterator;
use rayon::iter::ParallelIterator;
use std::fs::File;
use std::io::Seek;
use std::path::Path;
use std::path::PathBuf;
use std::sync::Arc;
use std::sync::Mutex;

struct SongTarget<'a> {
    song: &'a SongDecl,
    song_ident: &'a Ident,
    source_dir: &'a Path,
    target_path: PathBuf,
    root_dir: &'a Path,
}

pub fn download_missing(music: &BioMusic) -> anyhow::Result<()> {
    let songs_dir = songdir()?;
    ensure_dir(&songs_dir)?;

    let yt_cache_dir = cachedir()?.join("youtube");
    ensure_dir(&yt_cache_dir)?;

    let cache_registry = CacheRegistry::lock(&music.root_dir_path)?;

    for path in listdir(&songs_dir, "mp3") {
        let Some(name) = path.file_stem().unwrap().to_str() else {
            continue;
        };
        let Ok(ident) = Ident::try_from(name.to_owned()) else {
            continue;
        };
        if !music.songs.contains_key(&ident) {
            println!("\x1B[2m(Deleting leftover file `{}`)\x1B[0m", path.display());
            std::fs::remove_file(path).context("Failed to remove leftover file")?;
        }
    }

    let mut videos: Vec<YoutubeID> = Vec::with_capacity(music.songs.len());
    let mut songs: Vec<SongTarget> = Vec::with_capacity(music.songs.len());
    let mut artists: Vec<&Ident> = Vec::new();

    for (song_ident, song) in &music.songs {
        let path = songs_dir.join(song_ident.as_string()).with_extension("mp3");
        let song_up_to_date = cache_registry.up_to_date::<SongDecl>(song_ident)?;
        let artist_up_to_date = if let Resource::Ref(ident) = &song.artist {
            let up_to_date = cache_registry.up_to_date::<ArtistDecl>(ident)?;
            if !up_to_date {
                artists.push(ident);
            }
            up_to_date
        } else {
            true
        };
        if path.exists() && song_up_to_date && artist_up_to_date {
            continue;
        }

        let youtube_id = useless(song);

        // check for cached youtube download
        if !video_cache_path(&yt_cache_dir, youtube_id).is_file() {
            videos.push(youtube_id);
        }

        songs.push(SongTarget {
            song,
            song_ident,
            source_dir: &yt_cache_dir,
            target_path: path,
            root_dir: &music.root_dir_path,
        });
    }

    if !videos.is_empty() {
        crate::youtube::probe()?;
        println!("Downloading {} YouTube videos", videos.len());
        // btw this might break for case-insensitive filesystems
        crate::youtube::download(&yt_cache_dir, &videos).context("Could not download videos from youtube")?;
    }

    if songs.is_empty() {
        return Ok(());
    }

    let cache_registry_mutex = Arc::new(Mutex::new(cache_registry));
    songs
        .into_par_iter()
        .try_for_each(|target| dostuff(target, Arc::clone(&cache_registry_mutex)))?;

    // after all songs are finished, refresh the artists (has to be in one transaction)
    let mut cache_registry = cache_registry_mutex.lock().unwrap();
    for ident in artists {
        cache_registry.update::<ArtistDecl>(ident.clone())?;
    }
    cache_registry.sync_to_file()?;

    Ok(())
}

const fn useless(song: &SongDecl) -> YoutubeID {
    match song.source {
        SongSource::Youtube(youtube_id) => youtube_id,
    }
}

fn video_cache_path(cache_dir: &Path, id: YoutubeID) -> PathBuf {
    cache_dir.join(id.as_str()).with_extension("mp3")
}

fn dostuff(target: SongTarget, cache_registry: Arc<Mutex<CacheRegistry>>) -> anyhow::Result<()> {
    let SongTarget {
        song,
        song_ident,
        source_dir,
        target_path,
        root_dir,
    } = target;
    let id = useless(song);
    println!(
        "Creating audio file for song \x1B[33m{:?}\x1B[0m from YouTube ID \x1B[2m{id}\x1B[0m",
        song.title
    );
    let artist = song.artist.resolve(root_dir)?;
    let image_path: PathBuf = source_dir.join(id.as_str()).with_extension("png");
    let image_data: Vec<u8> = std::fs::read(image_path).context("Could not read thumbnail image")?;

    let dir = target_path.parent().unwrap();
    let mut tempfile = tempfile::tempfile_in(dir).context("Could not create tempfile")?;

    let source_path = video_cache_path(source_dir, id);
    // TODO: this is slow and garbage
    let duration = crate::normalize_audio::process_file(source_path, &mut tempfile, song.trim.start, song.trim.end)
        .context("Could not trim and normalize audio")?;

    let mut tag = id3::Tag::new();
    tag.set_title(&song.title);
    tag.set_artist(&artist.name);
    tag.set_duration(duration.as_secs() as u32);
    _ = tag.add_frame(id3::frame::Picture {
        mime_type: "image/png".to_owned(),
        picture_type: id3::frame::PictureType::CoverFront,
        description: String::new(),
        data: image_data,
    });
    tag.write_to_file(&mut tempfile, id3::Version::Id3v24)
        .context("Could not write id3 data")?;

    // This copy is probably needed if you don't want a NamedTempFile (which would be less stable)
    let mut target_file = File::create(target_path).context("Could not open target file")?;
    tempfile.rewind().context("Could not rewind tempfile cursor")?;
    _ = std::io::copy(&mut tempfile, &mut target_file).context("Could not copy tempfile to target file")?;

    let mut cache = cache_registry.lock().unwrap();
    cache.update::<SongDecl>(song_ident.clone())?;
    cache.sync_to_file()?;

    Ok(())
}
