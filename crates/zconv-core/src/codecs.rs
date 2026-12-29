use crate::probe::AudioFileInfo;
use serde::{Deserialize, Serialize};
use std::path::Path;

#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "snake_case")]
pub enum OutputFormat {
    Flac,
    Wav,
    Mp3,
    M4aAac,
    Alac,
    Aiff,
    OggVorbis,
    Opus,
    WavPack,
}

impl OutputFormat {
    pub fn extension(self) -> &'static str {
        match self {
            Self::Flac => "flac",
            Self::Wav => "wav",
            Self::Mp3 => "mp3",
            Self::M4aAac => "m4a",
            Self::Alac => "m4a",
            Self::Aiff => "aiff",
            Self::OggVorbis => "ogg",
            Self::Opus => "opus",
            Self::WavPack => "wv",
        }
    }

    pub fn display_name(self) -> &'static str {
        match self {
            Self::Flac => "FLAC",
            Self::Wav => "WAV",
            Self::Mp3 => "MP3 (LAME)",
            Self::M4aAac => "M4A (AAC)",
            Self::Alac => "ALAC (Apple Lossless)",
            Self::Aiff => "AIFF",
            Self::OggVorbis => "Ogg Vorbis",
            Self::Opus => "Opus",
            Self::WavPack => "WavPack",
        }
    }

    pub fn default_subfolder(self) -> &'static str {
        match self {
            Self::Flac => "FLAC",
            Self::Wav => "WAV",
            Self::Mp3 => "MP3",
            Self::M4aAac => "AAC",
            Self::Alac => "ALAC",
            Self::Aiff => "AIFF",
            Self::OggVorbis => "OGG",
            Self::Opus => "Opus",
            Self::WavPack => "WavPack",
        }
    }

    pub fn matches_source_extension(self, ext: &str) -> bool {
        let lower = ext.trim().trim_start_matches('.').to_ascii_lowercase();
        match self {
            Self::Flac => lower == "flac",
            Self::Wav => lower == "wav",
            Self::Mp3 => lower == "mp3",
            Self::M4aAac => matches!(lower.as_str(), "m4a" | "aac"),
            Self::Alac => lower == "alac",
            Self::Aiff => matches!(lower.as_str(), "aiff" | "aif" | "aifc"),
            Self::OggVorbis => matches!(lower.as_str(), "ogg" | "oga"),
            Self::Opus => lower == "opus",
            Self::WavPack => lower == "wv",
        }
    }
}

#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "snake_case")]
pub enum OutputMode {
    SameFolder,
    Subfolder,
    CustomFolder,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "snake_case")]
pub enum ConflictPolicy {
    Overwrite,
    Skip,
    AutoRename,
}

#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct ConversionOptions {
    pub format: OutputFormat,
    #[serde(default)]
    pub flac_level: Option<String>,
    #[serde(default)]
    pub mp3_quality: Option<String>,
    #[serde(default)]
    pub wav_bit_depth: Option<String>,
    #[serde(default)]
    pub aac_bitrate: Option<u32>,
    #[serde(default)]
    pub ogg_quality: Option<u8>,
    #[serde(default)]
    pub opus_bitrate: Option<u32>,
    #[serde(default)]
    pub wavpack_level: Option<u8>,
    #[serde(default)]
    pub bit_depth: Option<String>,
    #[serde(default)]
    pub sample_rate: Option<u32>,
    pub output_mode: OutputMode,
    #[serde(default)]
    pub subfolder_name: String,
    #[serde(default)]
    pub custom_folder: String,
    #[serde(default)]
    pub preserve_structure: bool,
    pub conflict_policy: ConflictPolicy,
    #[serde(default)]
    pub delete_source: bool,
    #[serde(default = "default_true")]
    pub preserve_metadata: bool,
    #[serde(default)]
    pub max_threads: usize,
    #[serde(default)]
    pub skip_same_format: bool,
    #[serde(default)]
    pub custom_stem_overrides: std::collections::HashMap<String, String>,
}

impl ConversionOptions {
    /// Returns true for high disk I/O uncompressed formats where capping auto-threads to 4
    /// avoids saturating SSD/HDD throughput on high-core-count CPUs.
    pub fn is_disk_heavy(&self) -> bool {
        match self.format {
            OutputFormat::Wav | OutputFormat::Aiff => true,
            OutputFormat::Flac => self
                .flac_level
                .as_deref()
                .map(|l| l.eq_ignore_ascii_case("uncompressed"))
                .unwrap_or(false),
            _ => false,
        }
    }
}

fn default_true() -> bool {
    true
}

impl Default for ConversionOptions {
    fn default() -> Self {
        Self {
            format: OutputFormat::Flac,
            flac_level: Some("5".into()),
            mp3_quality: Some("cbr_320".into()),
            wav_bit_depth: Some("source".into()),
            aac_bitrate: Some(256),
            ogg_quality: Some(6),
            opus_bitrate: Some(192),
            wavpack_level: Some(1),
            bit_depth: Some("source".into()),
            sample_rate: None,
            output_mode: OutputMode::SameFolder,
            subfolder_name: "FLAC".into(),
            custom_folder: String::new(),
            preserve_structure: true,
            conflict_policy: ConflictPolicy::Overwrite,
            delete_source: false,
            preserve_metadata: true,
            max_threads: 0,
            skip_same_format: false,
            custom_stem_overrides: std::collections::HashMap::new(),
        }
    }
}

fn push_resample_args(
    args: &mut Vec<String>,
    target_sr: Option<u32>,
    source_sr: u32,
    use_16bit_dither: bool,
) {
    let Some(sr) = target_sr else {
        return;
    };
    if source_sr == 0 || source_sr != sr {
        let dither = if use_16bit_dither {
            ":dither_method=triangular_hp"
        } else {
            ""
        };
        args.extend([
            "-af".into(),
            format!(
                "aresample=osr={}:filter_size=64:phase_shift=12:cutoff=0.985:kaiser_beta=12:precision=28{}",
                sr, dither
            ),
        ]);
    }
    args.extend(["-ar".into(), sr.to_string()]);
}

pub fn build_ffmpeg_args(
    input: &Path,
    temp_output: &Path,
    source_info: &AudioFileInfo,
    opts: &ConversionOptions,
) -> Vec<String> {
    let mut args: Vec<String> = vec![
        "-y".into(),
        "-hide_banner".into(),
        "-nostats".into(),
        "-loglevel".into(),
        "error".into(),
        "-i".into(),
        input.to_string_lossy().to_string(),
        "-map".into(),
        "0:a:0".into(),
        "-vn".into(),
        "-map_metadata".into(),
        "0".into(),
    ];

    let mut target_sr: Option<u32> = None;
    let mut use_16bit_dither = false;

    match opts.format {
        OutputFormat::Flac => {
            args.extend(["-c:a".into(), "flac".into()]);
            let lvl = opts.flac_level.as_deref().unwrap_or("5");
            if lvl.eq_ignore_ascii_case("uncompressed") {
                args.extend([
                    "-compression_level".into(),
                    "0".into(),
                    "-lpc_type".into(),
                    "none".into(),
                    "-min_prediction_order".into(),
                    "0".into(),
                    "-max_prediction_order".into(),
                    "0".into(),
                    "-ch_mode".into(),
                    "indep".into(),
                ]);
            } else {
                let n: u8 = lvl.parse().unwrap_or(5).min(8);
                args.extend(["-compression_level".into(), n.to_string()]);
            }

            match opts.bit_depth.as_deref().unwrap_or("source") {
                "16" => {
                    use_16bit_dither = true;
                    args.extend(["-sample_fmt".into(), "s16".into()]);
                }
                "24" => {
                    args.extend([
                        "-sample_fmt".into(),
                        "s32".into(),
                        "-bits_per_raw_sample".into(),
                        "24".into(),
                    ]);
                }
                _ => {}
            }

            target_sr = opts.sample_rate;
        }

        OutputFormat::Wav => {
            let depth = opts.wav_bit_depth.as_deref().unwrap_or("source");
            let pcm_codec = match depth {
                "16" => {
                    use_16bit_dither = true;
                    "pcm_s16le"
                }
                "24" => "pcm_s24le",
                "32f" => "pcm_f32le",
                _ => {
                    if source_info.bit_depth >= 32 {
                        "pcm_f32le"
                    } else if source_info.bit_depth == 24 {
                        "pcm_s24le"
                    } else {
                        use_16bit_dither = true;
                        "pcm_s16le"
                    }
                }
            };
            args.extend(["-c:a".into(), pcm_codec.into()]);
            target_sr = opts.sample_rate;
        }

        OutputFormat::Aiff => {
            let depth = opts.wav_bit_depth.as_deref().unwrap_or("source");
            let pcm_codec = match depth {
                "16" => {
                    use_16bit_dither = true;
                    "pcm_s16be"
                }
                "24" => "pcm_s24be",
                "32f" => "pcm_f32be",
                _ => {
                    if source_info.bit_depth >= 32 {
                        "pcm_f32be"
                    } else if source_info.bit_depth == 24 {
                        "pcm_s24be"
                    } else {
                        use_16bit_dither = true;
                        "pcm_s16be"
                    }
                }
            };
            args.extend([
                "-c:a".into(),
                pcm_codec.into(),
                "-write_id3v2".into(),
                "1".into(),
            ]);
            target_sr = opts.sample_rate;
        }

        OutputFormat::Mp3 => {
            args.extend(["-c:a".into(), "libmp3lame".into()]);
            let q = opts.mp3_quality.as_deref().unwrap_or("cbr_320");
            match q {
                "cbr_320" => args.extend(["-b:a".into(), "320k".into()]),
                "cbr_256" => args.extend(["-b:a".into(), "256k".into()]),
                "cbr_192" => args.extend(["-b:a".into(), "192k".into()]),
                "cbr_128" => args.extend(["-b:a".into(), "128k".into()]),
                "vbr_0" => args.extend(["-q:a".into(), "0".into()]),
                "vbr_2" => args.extend(["-q:a".into(), "2".into()]),
                "vbr_4" => args.extend(["-q:a".into(), "4".into()]),
                _ => args.extend(["-b:a".into(), "320k".into()]),
            }
            args.extend(["-id3v2_version".into(), "3".into()]);
            if let Some(sr) = opts.sample_rate {
                target_sr = Some(sr.min(48000));
            } else if source_info.sample_rate_hz > 48000 {
                // MP3 spec supports at most 48 kHz
                target_sr = Some(48000);
            }
        }

        OutputFormat::M4aAac => {
            let br = opts.aac_bitrate.unwrap_or(256).clamp(64, 320);
            args.extend([
                "-c:a".into(),
                "aac".into(),
                "-b:a".into(),
                format!("{}k", br),
                "-movflags".into(),
                "+faststart".into(),
            ]);
            if let Some(sr) = opts.sample_rate {
                target_sr = Some(sr.min(96000));
            } else if source_info.sample_rate_hz > 96000 {
                target_sr = Some(96000);
            }
        }

        OutputFormat::Alac => {
            args.extend(["-c:a".into(), "alac".into()]);
            match opts.bit_depth.as_deref().unwrap_or("source") {
                "16" => {
                    use_16bit_dither = true;
                    args.extend(["-sample_fmt".into(), "s16p".into()]);
                }
                "24" => {
                    args.extend(["-sample_fmt".into(), "s32p".into()]);
                }
                _ => {}
            }
            args.extend(["-movflags".into(), "+faststart".into()]);
            target_sr = opts.sample_rate;
        }

        OutputFormat::OggVorbis => {
            let q = opts.ogg_quality.unwrap_or(6).min(10);
            args.extend([
                "-c:a".into(),
                "libvorbis".into(),
                "-q:a".into(),
                q.to_string(),
            ]);
            target_sr = opts.sample_rate;
        }

        OutputFormat::Opus => {
            let br = opts.opus_bitrate.unwrap_or(192).clamp(32, 510);
            args.extend([
                "-c:a".into(),
                "libopus".into(),
                "-b:a".into(),
                format!("{}k", br),
                "-vbr".into(),
                "on".into(),
            ]);
            if let Some(sr) = opts.sample_rate {
                // Opus natively supports 8000, 12000, 16000, 24000, 48000
                let valid_sr = match sr {
                    8000 | 12000 | 16000 | 24000 | 48000 => sr,
                    _ => 48000,
                };
                target_sr = Some(valid_sr);
            }
        }

        OutputFormat::WavPack => {
            let lvl = opts.wavpack_level.unwrap_or(1).min(3);
            args.extend([
                "-c:a".into(),
                "wavpack".into(),
                "-compression_level".into(),
                lvl.to_string(),
            ]);
            target_sr = opts.sample_rate;
        }
    }

    push_resample_args(&mut args, target_sr, source_info.sample_rate_hz, use_16bit_dither);

    args.extend([
        "-progress".into(),
        "pipe:1".into(),
        temp_output.to_string_lossy().to_string(),
    ]);

    args
}
