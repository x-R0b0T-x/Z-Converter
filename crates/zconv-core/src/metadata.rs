use lofty::ape::ApeTag;
use lofty::config::WriteOptions;
use lofty::file::{AudioFile, TaggedFileExt};
use lofty::picture::Picture;
use lofty::probe::Probe;
use lofty::tag::{ItemKey, ItemValue, Tag, TagExt, TagItem, TagType};
use std::path::Path;

fn preferred_target_tag_type(dst: &Path) -> TagType {
    match dst
        .extension()
        .and_then(|e| e.to_str())
        .map(|s| s.to_ascii_lowercase())
        .as_deref()
    {
        Some("flac" | "ogg" | "oga" | "opus" | "spx") => TagType::VorbisComments,
        Some("mp3" | "wav" | "aiff" | "aif" | "aifc") => TagType::Id3v2,
        Some("m4a" | "mp4" | "m4b" | "alac" | "aac") => TagType::Mp4Ilst,
        Some("wv" | "ape" | "mpc") => TagType::Ape,
        _ => TagType::Id3v2,
    }
}

fn is_text_item_safe(key: &ItemKey) -> bool {
    !matches!(key, ItemKey::Unknown(_))
}

/// Copies all metadata tags and embedded album cover art from `src` to `dst` using `lofty`.
/// Follows Z-Tag's rule: prefers ID3v2 over APEv2 on MP3 sources, and writes Unicode ID3v2 on WAV/AIFF.
pub fn copy_tags_and_cover(src: &Path, dst: &Path) -> Result<(), String> {
    let src_ext = src
        .extension()
        .and_then(|e| e.to_str())
        .map(|s| s.to_ascii_lowercase())
        .unwrap_or_default();

    let src_tagged = Probe::open(src)
        .map_err(|e| format!("Failed to open source for tags: {}", e))?
        .read()
        .map_err(|e| format!("Failed to read source tags: {}", e))?;

    let src_tag = if src_ext == "mp3" {
        src_tagged
            .tag(TagType::Id3v2)
            .or_else(|| src_tagged.primary_tag())
            .or_else(|| src_tagged.first_tag())
    } else {
        src_tagged
            .primary_tag()
            .or_else(|| src_tagged.first_tag())
    };

    let Some(source_tag) = src_tag else {
        return Ok(());
    };

    let items: Vec<(ItemKey, ItemValue)> = source_tag
        .items()
        .filter(|it| is_text_item_safe(it.key()))
        .map(|it| (it.key().clone(), it.value().clone()))
        .collect();

    let pictures: Vec<Picture> = source_tag.pictures().to_vec();

    if items.is_empty() && pictures.is_empty() {
        return Ok(());
    }

    let target_type = preferred_target_tag_type(dst);
    let mut dst_tagged = Probe::open(dst)
        .map_err(|e| format!("Failed to open destination for tags: {}", e))?
        .read()
        .map_err(|e| format!("Failed to read destination: {}", e))?;

    if dst_tagged.tag(target_type).is_none() {
        dst_tagged.insert_tag(Tag::new(target_type));
    }

    let dst_tag = dst_tagged
        .tag_mut(target_type)
        .ok_or_else(|| "Unable to create target tag container".to_string())?;

    // Clear existing FFmpeg-copied items to avoid duplicates when inserting lofty items
    for (key, value) in items {
        dst_tag.remove_key(&key);
        dst_tag.insert(TagItem::new(key, value));
    }

    // Clear any existing pictures and push all source covers
    while dst_tag.picture_count() > 0 {
        dst_tag.remove_picture_type(dst_tag.pictures()[0].pic_type());
        if dst_tag.picture_count() > 0 {
            let _ = dst_tag.remove_picture(0);
        }
    }
    for pic in pictures {
        dst_tag.push_picture(pic);
    }

    let write_opts = WriteOptions::default();
    if target_type == TagType::Ape {
        // lofty's generic TaggedFile::save_to_path drops pictures on APEv2;
        // converting to ApeTag preserves Cover Art (Front) binary items properly.
        let ape_tag: ApeTag = dst_tag.clone().into();
        ape_tag
            .save_to_path(dst, write_opts)
            .map_err(|e| format!("Failed to save APE tags to {}: {}", dst.display(), e))?;
    } else {
        dst_tagged
            .save_to_path(dst, write_opts)
            .map_err(|e| format!("Failed to save tags to {}: {}", dst.display(), e))?;
    }

    Ok(())
}
