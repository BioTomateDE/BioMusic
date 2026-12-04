use std::sync::LazyLock;

use anyhow::Context;
use reqwest::blocking::Client;
use reqwest::blocking::Response;

use crate::youtube::id::YoutubeID;

const DASHES: &[char] = &['-', '–', '‒', '–', '—'];
const BRACKETS: &[(char, char)] = &[('(', ')'), ('[', ']'), ('（', '）'), ('【', '】')];
// const START_BRACKETS: &[char] = &['(', '[', '（', '【'];
//const END_BRACKETS: &[char] = &[')', ']', '）', '】'];

/// Metadata for a Youtube video.
#[derive(Debug, Clone, PartialEq, Eq, serde::Deserialize)]
#[allow(unused)]
pub struct VideoMetadata {
    pub title: String,
    pub author_name: String,
    pub author_url: String,
    // type: video
    pub height: u32,
    pub width: u32,
    // version: "1.0"
    // provider_name: "YouTube"
    // provider_url: "https://www.youtube.com/"
    pub thumbnail_height: u32,
    pub thumbnail_width: u32,
    pub thumbnail_url: String,
    // html: string containing iframe tag
}

impl VideoMetadata {
    /// Gets the author name without the potential `- Topic` bs.
    pub fn author_name(&self) -> &str {
        self.author_name
            .trim_suffix(" - Topic")
            .trim_suffix("vevo")
            .trim_suffix("VEVO")
    }

    /// Tries to strip the title to just the song name.
    pub fn title_trimmed(&self) -> String {
        let author = self.author_name();
        let parts = self.title.split(DASHES).map(str::trim);
        let parts = parts.filter(|p| !p.is_empty() && !fuzzy_contains(p, author));
        let parts = parts.map(|p| remove_brackets(p.to_owned()));
        let mut parts = parts.filter(|p| !p.is_empty());
        parts.next_back().unwrap_or_else(|| self.title.clone())
    }
}

static CLIENT: LazyLock<Client> = LazyLock::new(Client::new);

/// Fetches [`VideoMetadata`] for a Youtube video using the official `/oembed` endpoint.
pub fn fetch_video_metadata(video_id: YoutubeID) -> anyhow::Result<VideoMetadata> {
    let video_url = format!("youtube.com/watch?v={video_id}"); // youtu.be links don't work here
    let ctx = || format!("Failed to fetch metadata of YouTube video `{video_id}`");

    let resp: Response = CLIENT
        .get("https://youtube.com/oembed")
        .query(&[("url", &*video_url), ("format", "json")])
        .send()
        .context("Failed to send request to YouTube's oembed endpoint")
        .with_context(ctx)?
        .error_for_status()
        .with_context(ctx)?;

    let metadata: VideoMetadata = resp.json().with_context(ctx)?;
    Ok(metadata)
}

fn fuzzy_contains(string: &str, substring: &str) -> bool {
    // whatever
    let string = string.trim().to_lowercase();
    let substring = substring.trim().to_lowercase();
    string.contains(&substring)
}

fn remove_brackets(mut string: String) -> String {
    'outer: loop {
        for &(start_char, end_char) in BRACKETS {
            let Some(start_idx) = string.find(start_char) else {
                continue;
            };
            let Some(end_idx) = string[start_idx..].find(end_char) else {
                continue;
            };
            _ = string.drain(start_idx..=start_idx + end_idx);
            continue 'outer;
        }
        break;
    }

    // non-cloning/in-place trim
    while string.chars().next().is_some_and(char::is_whitespace) {
        _ = string.remove(0);
    }
    while let Some(ch) = string.chars().next_back()
        && ch.is_whitespace()
    {
        _ = string.remove(string.len() - ch.len_utf8());
    }

    string
}
