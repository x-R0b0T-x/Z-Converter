use std::collections::HashSet;
use std::path::{Path, PathBuf};
use walkdir::WalkDir;

pub const SUPPORTED_EXTENSIONS: &[&str] = &[
    "flac", "mp3", "wav", "aiff", "aif", "aifc", "m4a", "mp4", "m4b", "aac", "alac", "ogg", "oga",
    "opus", "spx", "ape", "wv", "mpc", "dsf", "tta", "mka", "wma", "asf", "webm",
];

#[derive(Debug, Clone)]
pub struct InputEntry {
    pub path: PathBuf,
    pub root_dir: Option<PathBuf>,
}

pub fn is_supported_audio(path: &Path) -> bool {
    if !path.is_file() {
        return false;
    }
    path.extension()
        .and_then(|e| e.to_str())
        .map(|ext| {
            let lower = ext.to_ascii_lowercase();
            SUPPORTED_EXTENSIONS.contains(&lower.as_str())
        })
        .unwrap_or(false)
}

/// Expands files and folders into a deduplicated, naturally sorted list of supported audio files,
/// retaining `root_dir` for folder inputs so folder structure can be preserved on output.
pub fn expand_input_paths(inputs: &[PathBuf]) -> Vec<InputEntry> {
    let mut seen = HashSet::new();
    let mut out = Vec::new();

    for input in inputs {
        if input.is_dir() {
            let root = input.clone();
            for entry in WalkDir::new(input)
                .follow_links(false)
                .into_iter()
                .filter_map(|e| e.ok())
            {
                let p = entry.into_path();
                if is_supported_audio(&p) {
                    let key = canonical_key(&p);
                    if seen.insert(key) {
                        out.push(InputEntry {
                            path: p,
                            root_dir: Some(root.clone()),
                        });
                    }
                }
            }
        } else if is_supported_audio(input) {
            let key = canonical_key(input);
            if seen.insert(key) {
                out.push(InputEntry {
                    path: input.clone(),
                    root_dir: None,
                });
            }
        }
    }

    out.sort_by(|a, b| nat_cmp(&a.path.to_string_lossy(), &b.path.to_string_lossy()));
    out
}

pub fn canonical_key(p: &Path) -> String {
    std::fs::canonicalize(p)
        .unwrap_or_else(|_| p.to_path_buf())
        .to_string_lossy()
        .to_ascii_lowercase()
}

/// Lightweight natural sort (so `track 2` comes before `track 10`).
pub fn nat_cmp(a: &str, b: &str) -> std::cmp::Ordering {
    let mut ai = a.chars().peekable();
    let mut bi = b.chars().peekable();

    loop {
        match (ai.peek(), bi.peek()) {
            (None, None) => return std::cmp::Ordering::Equal,
            (None, Some(_)) => return std::cmp::Ordering::Less,
            (Some(_), None) => return std::cmp::Ordering::Greater,
            (Some(&ac), Some(&bc)) if ac.is_ascii_digit() && bc.is_ascii_digit() => {
                let mut an = String::new();
                while let Some(&c) = ai.peek() {
                    if c.is_ascii_digit() {
                        an.push(c);
                        ai.next();
                    } else {
                        break;
                    }
                }
                let mut bn = String::new();
                while let Some(&c) = bi.peek() {
                    if c.is_ascii_digit() {
                        bn.push(c);
                        bi.next();
                    } else {
                        break;
                    }
                }
                let av = an.trim_start_matches('0');
                let bv = bn.trim_start_matches('0');
                let ord = av.len().cmp(&bv.len()).then_with(|| av.cmp(bv));
                if ord != std::cmp::Ordering::Equal {
                    return ord;
                }
            }
            (Some(&ac), Some(&bc)) => {
                let ord = ac.to_ascii_lowercase().cmp(&bc.to_ascii_lowercase());
                if ord != std::cmp::Ordering::Equal {
                    return ord;
                }
                ai.next();
                bi.next();
            }
        }
    }
}
