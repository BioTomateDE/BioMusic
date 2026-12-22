use std::collections::BTreeMap;

use crate::BioMusic;
use crate::cache::CachableResource;
use crate::cache::CacheRegistry;
use crate::ident::Ident;
use crate::io::write_toml_dir;

pub fn format_files(music: &BioMusic) -> anyhow::Result<()> {
    let mut cache = CacheRegistry::lock(&music.root_dir_path)?;

    let song_statuses = get_statuses(&music.songs, &cache)?;
    let artist_statuses = get_statuses(&music.artists, &cache)?;

    let root = &music.root_dir_path;
    write_toml_dir(&music.games, root)?;
    write_toml_dir(&music.artists, root)?;
    write_toml_dir(&music.songs, root)?;

    update_statuses(&music.songs, &song_statuses, &mut cache)?;
    update_statuses(&music.artists, &artist_statuses, &mut cache)?;
    cache.sync_to_file()?;
    Ok(())
}

fn get_statuses<T: CachableResource>(map: &BTreeMap<Ident, T>, cache: &CacheRegistry) -> anyhow::Result<Box<[bool]>> {
    map.keys().map(|ident| cache.up_to_date::<T>(ident)).collect()
}

/// Update cached mtimes so that formatting doesn't invalidate the caches.
/// The up-to-date statuses need to be collected before writing the files,
/// so that modified files are still marked as not-up-to-date even after formatting.
fn update_statuses<T: CachableResource>(
    map: &BTreeMap<Ident, T>,
    statuses: &[bool],
    cache: &mut CacheRegistry,
) -> anyhow::Result<()> {
    assert_eq!(map.len(), statuses.len());
    for (ident, &up_to_date) in map.keys().zip(statuses) {
        if up_to_date {
            cache.update::<T>(ident.clone())?;
        }
    }
    Ok(())
}
