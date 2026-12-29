use crate::formats::InputEntry;
use lofty::config::ParseOptions;
use lofty::file::{AudioFile, TaggedFileExt};
use lofty::probe::Probe;
use lofty::tag::Accessor;
use serde::{Deserialize, Serialize};
use std::path::Path;

#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct AudioFileInfo {
    pub path: String,
    pub file_name: String,
    pub extension: String,
    pub parent_dir: String,
    pub relative_dir: String,
    pub size_bytes: u64,
    pub duration_secs: f64,
    pub bitrate_kbps: u32,
    pub sample_rate_hz: u32,
    pub bit_depth: u8,
    pub channels: u8,
    pub codec_label: String,
    pub artist: String,
    pub title: String,
    pub album: String,
    pub has_cover: bool,
}

pub fn probe_entry(entry: &InputEntry) -> AudioFileInfo {
    let path = &entry.path;
    let file_name = path
        .file_name()
        .map(|s| s.to_string_lossy().to_string())
        .unwrap_or_default();
    let extension = path
        .extension()
        .map(|s| s.to_string_lossy().to_ascii_lowercase())
        .unwrap_or_default();
    let parent_dir = path
        .parent()
        .map(|p| p.to_string_lossy().to_string())
        .unwrap_or_default();
    let relative_dir = match (&entry.root_dir, path.parent()) {
        (Some(root), Some(parent)) => parent
            .strip_prefix(root)
            .ok()
            .map(|rel| rel.to_string_lossy().to_string())
            .unwrap_or_default(),
        _ => String::new(),
    };
    let size_bytes = std::fs::metadata(path).map(|m| m.len()).unwrap_or(0);

    let mut info = AudioFileInfo {
        path: path.to_string_lossy().to_string(),
        file_name,
        extension: extension.clone(),
        parent_dir,
        relative_dir,
        size_bytes,
        duration_secs: 0.0,
        bitrate_kbps: 0,
        sample_rate_hz: 0,
        bit_depth: 0,
        channels: 0,
        codec_label: extension.to_ascii_uppercase(),
        artist: String::new(),
        title: String::new(),
        album: String::new(),
        has_cover: false,
    };

    if let Ok(probe) = Probe::open(path) {
        let opts = ParseOptions::new();
        if let Ok(tagged) = probe.options(opts).read() {
            let props = tagged.properties();
            info.duration_secs = props.duration().as_secs_f64();
            info.bitrate_kbps = props.audio_bitrate().unwrap_or(0);
            info.sample_rate_hz = props.sample_rate().unwrap_or(0);
            info.bit_depth = props.bit_depth().unwrap_or(0);
            info.channels = props.channels().unwrap_or(0);

            // Prefer ID3v2 over APEv2 on MP3, matching Z-Tag convention
            let tag = if extension == "mp3" {
                tagged
                    .tag(lofty::tag::TagType::Id3v2)
                    .or_else(|| tagged.primary_tag())
                    .or_else(|| tagged.first_tag())
            } else {
                tagged.primary_tag().or_else(|| tagged.first_tag())
            };

            if let Some(t) = tag {
                info.artist = t.artist().map(|s| s.to_string()).unwrap_or_default();
                info.title = t.title().map(|s| s.to_string()).unwrap_or_default();
                info.album = t.album().map(|s| s.to_string()).unwrap_or_default();
                info.has_cover = t.picture_count() > 0
                    || t.items().any(|it| {
                        matches!(it.value(), lofty::tag::ItemValue::Binary(_))
                            && matches!(it.key(), lofty::tag::ItemKey::Unknown(k) if k.to_ascii_lowercase().starts_with("cover art"))
                    });
            }
        }
    }

    // Fill nicer codec label
    info.codec_label = codec_display_label(&extension, info.bit_depth);
    info
}

pub fn probe_path(path: &Path) -> AudioFileInfo {
    probe_entry(&InputEntry {
        path: path.to_path_buf(),
        root_dir: None,
    })
}

fn codec_display_label(ext: &str, bit_depth: u8) -> String {
    match ext {
        "flac" => "FLAC".into(),
        "wav" => {
            if bit_depth > 0 {
                format!("WAV {}-bit", bit_depth)
            } else {
                "WAV".into()
            }
        }
        "aiff" | "aif" | "aifc" => "AIFF".into(),
        "mp3" => "MP3".into(),
        "m4a" | "mp4" => "M4A".into(),
        "m4b" => "M4B".into(),
        "aac" => "AAC".into(),
        "alac" => "ALAC".into(),
        "ogg" | "oga" => "OGG".into(),
        "opus" => "Opus".into(),
        "spx" => "Speex".into(),
        "ape" => "APE".into(),
        "wv" => "WavPack".into(),
        "mpc" => "Musepack".into(),
        "dsf" => "DSD".into(),
        "tta" => "TTA".into(),
        "mka" => "MKA".into(),
        "wma" | "asf" => "WMA".into(),
        "webm" => "WebM".into(),
        other => other.to_ascii_uppercase(),
    }
}
