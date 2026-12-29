use lofty::config::{ParseOptions, WriteOptions};
use lofty::file::{AudioFile, TaggedFileExt};
use lofty::picture::{MimeType, Picture, PictureType};
use lofty::probe::Probe;
use lofty::tag::{Accessor, Tag, TagType};
use std::path::{Path, PathBuf};
use zconv_core::codecs::{ConflictPolicy, ConversionOptions, OutputFormat, OutputMode};
use zconv_core::engine::{run_batch_conversion, CancellationController};
use zconv_core::probe::probe_path;

fn find_test_ffmpeg() -> Option<PathBuf> {
    if let Ok(p) = std::env::var("ZCONV_TEST_FFMPEG") {
        let pb = PathBuf::from(p);
        if pb.is_file() {
            return Some(pb);
        }
    }
    if let Some(local) = std::env::var_os("LOCALAPPDATA") {
        let p = PathBuf::from(local).join("Z-Converter").join("bin").join("ffmpeg.exe");
        if p.is_file() {
            return Some(p);
        }
    }
    let fallback = PathBuf::from(r"D:\Mes Documents\Mes logiciels\Medias\Audio\Ultimate Vocal Remover\ffmpeg.exe");
    if fallback.is_file() {
        return Some(fallback);
    }
    None
}

fn decompress_embedded_ffmpeg(target: &Path) -> bool {
    let zst_path = PathBuf::from(env!("CARGO_MANIFEST_DIR"))
        .join("..")
        .join("..")
        .join("src-tauri")
        .join("embedded")
        .join("ffmpeg.exe.zst");
    if !zst_path.is_file() {
        return false;
    }
    let in_f = std::fs::File::open(zst_path).unwrap();
    let mut dec = zstd::stream::Decoder::new(in_f).unwrap();
    let mut out_f = std::fs::File::create(target).unwrap();
    std::io::copy(&mut dec, &mut out_f).unwrap();
    true
}

/// Minimal valid 1x1 PNG bytes
fn tiny_png() -> Vec<u8> {
    vec![
        0x89, 0x50, 0x4E, 0x47, 0x0D, 0x0A, 0x1A, 0x0A, 0x00, 0x00, 0x00, 0x0D, 0x49, 0x48,
        0x44, 0x52, 0x00, 0x00, 0x00, 0x01, 0x00, 0x00, 0x00, 0x01, 0x08, 0x02, 0x00, 0x00,
        0x00, 0x90, 0x77, 0x53, 0xDE, 0x00, 0x00, 0x00, 0x0C, 0x49, 0x44, 0x41, 0x54, 0x08,
        0xD7, 0x63, 0xF8, 0xCF, 0xC0, 0x00, 0x00, 0x03, 0x01, 0x01, 0x00, 0x18, 0xDD, 0x8D,
        0xB0, 0x00, 0x00, 0x00, 0x00, 0x49, 0x45, 0x4E, 0x44, 0xAE, 0x42, 0x60, 0x82,
    ]
}

/// Writes a 2-second 44.1 kHz 16-bit stereo WAV with a rich harmonic sine wave (compressible!)
fn create_test_wav_with_tags(path: &Path) {
    let sample_rate = 44100u32;
    let channels = 2u16;
    let bits_per_sample = 16u16;
    let num_samples = sample_rate as usize * 2;
    let data_bytes = (num_samples * channels as usize * 2) as u32;

    let mut buf = Vec::with_capacity(44 + data_bytes as usize);
    buf.extend_from_slice(b"RIFF");
    buf.extend_from_slice(&(36 + data_bytes).to_le_bytes());
    buf.extend_from_slice(b"WAVE");
    buf.extend_from_slice(b"fmt ");
    buf.extend_from_slice(&16u32.to_le_bytes());
    buf.extend_from_slice(&1u16.to_le_bytes()); // PCM
    buf.extend_from_slice(&channels.to_le_bytes());
    buf.extend_from_slice(&sample_rate.to_le_bytes());
    let byte_rate = sample_rate * channels as u32 * (bits_per_sample as u32 / 8);
    buf.extend_from_slice(&byte_rate.to_le_bytes());
    let block_align = channels * (bits_per_sample / 8);
    buf.extend_from_slice(&block_align.to_le_bytes());
    buf.extend_from_slice(&bits_per_sample.to_le_bytes());
    buf.extend_from_slice(b"data");
    buf.extend_from_slice(&data_bytes.to_le_bytes());

    for i in 0..num_samples {
        let t = i as f32 / sample_rate as f32;
        let left = (0.4 * (2.0 * std::f32::consts::PI * 440.0 * t).sin() * 32767.0) as i16;
        let right = (0.4 * (2.0 * std::f32::consts::PI * 660.0 * t).sin() * 32767.0) as i16;
        buf.extend_from_slice(&left.to_le_bytes());
        buf.extend_from_slice(&right.to_le_bytes());
    }
    std::fs::write(path, buf).unwrap();

    // Add Unicode ID3v2 tags + cover art
    let mut tagged = Probe::open(path).unwrap().options(ParseOptions::new()).read().unwrap();
    let mut tag = Tag::new(TagType::Id3v2);
    tag.set_artist("Étienne de Crécy".into());
    tag.set_title("Été Indien".into());
    tag.set_album("Nuit Électronique".into());
    tag.set_genre("Électro".into());
    tag.set_year(2026);
    tag.set_track(1);
    let pic = Picture::new_unchecked(PictureType::CoverFront, Some(MimeType::Png), None, tiny_png());
    tag.push_picture(pic);
    tagged.insert_tag(tag);
    tagged.save_to_path(path, WriteOptions::default()).unwrap();
}

fn assert_tags_and_cover(path: &Path, expect_cover: bool) {
    let ext = path.extension().and_then(|e| e.to_str()).unwrap_or("").to_ascii_lowercase();
    let tagged = Probe::open(path)
        .unwrap_or_else(|e| panic!("Probe failed for {}: {}", path.display(), e))
        .read()
        .unwrap_or_else(|e| panic!("Read failed for {}: {}", path.display(), e));
    let tag = if ext == "mp3" {
        tagged
            .tag(TagType::Id3v2)
            .or_else(|| tagged.primary_tag())
            .or_else(|| tagged.first_tag())
    } else {
        tagged.primary_tag().or_else(|| tagged.first_tag())
    }
    .unwrap_or_else(|| panic!("No tag found in {}", path.display()));

    assert_eq!(tag.artist().as_deref(), Some("Étienne de Crécy"), "artist mismatch in {}", path.display());
    assert_eq!(tag.title().as_deref(), Some("Été Indien"), "title mismatch in {}", path.display());
    assert_eq!(tag.album().as_deref(), Some("Nuit Électronique"), "album mismatch in {}", path.display());
    if expect_cover {
        let has_ape_cover = ext == "wv"
            && tag.items().any(|it| {
                matches!(it.value(), lofty::tag::ItemValue::Binary(_))
                    && matches!(it.key(), lofty::tag::ItemKey::Unknown(k) if k.eq_ignore_ascii_case("Cover Art (Front)"))
            });
        let has_raw_ape_pic = if ext == "wv" {
            let f = std::fs::File::open(path).unwrap();
            let mut r = std::io::BufReader::new(f);
            let _ = &mut r;
            has_ape_cover || {
                let bytes = std::fs::read(path).unwrap();
                bytes.windows(b"Cover Art (Front)".len()).any(|w| w == b"Cover Art (Front)")
            }
        } else {
            false
        };
        assert!(
            tag.picture_count() > 0 || has_raw_ape_pic,
            "cover missing in {}",
            path.display()
        );
    }
}

#[test]
fn converts_all_formats_with_tags_cover_and_conflicts() {
    let tmp = std::env::temp_dir().join(format!("zconv_integration_{}", std::process::id()));
    let _ = std::fs::remove_dir_all(&tmp);
    std::fs::create_dir_all(&tmp).unwrap();

    let ffmpeg = find_test_ffmpeg().unwrap_or_else(|| {
        let extracted = tmp.join("ffmpeg.exe");
        assert!(decompress_embedded_ffmpeg(&extracted), "No FFmpeg found for integration test");
        extracted
    });

    let src_wav = tmp.join("source.wav");
    create_test_wav_with_tags(&src_wav);
    let wav_info = probe_path(&src_wav);
    assert!(wav_info.has_cover);

    // 1. WAV -> FLAC Level 5
    let flac5_dir = tmp.join("flac5");
    let mut opts = ConversionOptions::default();
    opts.format = OutputFormat::Flac;
    opts.flac_level = Some("5".into());
    opts.output_mode = OutputMode::CustomFolder;
    opts.custom_folder = flac5_dir.to_string_lossy().to_string();
    let s = run_batch_conversion(&ffmpeg, &[wav_info.clone()], &opts, CancellationController::new(), |_| {});
    assert_eq!(s.succeeded, 1, "FLAC L5 failed");
    let flac5 = flac5_dir.join("source.flac");
    assert_tags_and_cover(&flac5, true);

    // 2. WAV -> FLAC Uncompressed (should be strictly larger than Level 5!)
    let flac_unc_dir = tmp.join("flac_unc");
    opts.flac_level = Some("uncompressed".into());
    opts.custom_folder = flac_unc_dir.to_string_lossy().to_string();
    let s = run_batch_conversion(&ffmpeg, &[wav_info.clone()], &opts, CancellationController::new(), |_| {});
    assert_eq!(s.succeeded, 1, "FLAC Uncompressed failed");
    let flac_unc = flac_unc_dir.join("source.flac");
    assert_tags_and_cover(&flac_unc, true);
    let size_l5 = std::fs::metadata(&flac5).unwrap().len();
    let size_unc = std::fs::metadata(&flac_unc).unwrap().len();
    assert!(
        size_unc > size_l5,
        "Expected uncompressed FLAC ({}) > level 5 FLAC ({})",
        size_unc,
        size_l5
    );

    // 3. In-place FLAC Uncompressed -> FLAC Level 8 (Overwrite same file!)
    let flac_unc_info = probe_path(&flac_unc);
    let mut inplace_opts = ConversionOptions::default();
    inplace_opts.format = OutputFormat::Flac;
    inplace_opts.flac_level = Some("8".into());
    inplace_opts.output_mode = OutputMode::SameFolder;
    inplace_opts.conflict_policy = ConflictPolicy::Overwrite;
    inplace_opts.delete_source = true; // Must NOT delete same file!
    let s = run_batch_conversion(&ffmpeg, &[flac_unc_info], &inplace_opts, CancellationController::new(), |_| {});
    assert_eq!(s.succeeded, 1, "In-place FLAC re-encode failed");
    assert!(flac_unc.exists(), "In-place file must still exist even when delete_source=true");
    assert_tags_and_cover(&flac_unc, true);

    let flac5_info = probe_path(&flac5);

    // 4. All remaining formats from FLAC L5
    let cases: Vec<(&str, OutputFormat, Option<&str>, Option<&str>)> = vec![
        ("mp3_cbr320", OutputFormat::Mp3, Some("cbr_320"), None),
        ("mp3_vbr0", OutputFormat::Mp3, Some("vbr_0"), None),
        ("wav24", OutputFormat::Wav, None, Some("24")),
        ("aiff16", OutputFormat::Aiff, None, Some("16")),
        ("m4a_aac", OutputFormat::M4aAac, None, None),
        ("alac", OutputFormat::Alac, None, None),
        ("ogg", OutputFormat::OggVorbis, None, None),
        ("opus", OutputFormat::Opus, None, None),
        ("wavpack", OutputFormat::WavPack, None, None),
    ];

    for (label, format, mp3_q, wav_d) in cases {
        let out_dir = tmp.join(label);
        let mut o = ConversionOptions::default();
        o.format = format;
        o.mp3_quality = mp3_q.map(|s| s.to_string());
        o.wav_bit_depth = wav_d.map(|s| s.to_string());
        o.output_mode = OutputMode::CustomFolder;
        o.custom_folder = out_dir.to_string_lossy().to_string();

        let warnings = std::sync::Mutex::new(Vec::new());
        let summary = run_batch_conversion(&ffmpeg, &[flac5_info.clone()], &o, CancellationController::new(), |evt| {
            if let Some(w) = evt.warning {
                warnings.lock().unwrap().push(w);
            }
        });
        let warnings = warnings.into_inner().unwrap();
        assert!(warnings.is_empty(), "{} had metadata warnings: {:?}", label, warnings);
        assert_eq!(summary.succeeded, 1, "{} failed (errors: {})", label, summary.failed);
        let out_file = out_dir.join(format!("source.{}", format.extension()));
        assert!(out_file.exists(), "{} output missing", label);
        assert_tags_and_cover(&out_file, true);
    }

    // 5. Conflict detection & custom stem override + Skip + AutoRename
    let mut skip_opts = ConversionOptions::default();
    skip_opts.format = OutputFormat::Flac;
    skip_opts.output_mode = OutputMode::CustomFolder;
    skip_opts.custom_folder = flac5_dir.to_string_lossy().to_string();
    skip_opts.conflict_policy = ConflictPolicy::Skip;

    let conflicts = zconv_core::engine::find_output_conflicts(&[wav_info.clone()], &skip_opts).unwrap();
    assert_eq!(conflicts.len(), 1, "Expected 1 existing output conflict");
    assert_eq!(conflicts[0].suggested_file_name, "source (1).flac");
    assert!(!conflicts[0].is_same_as_source);

    let s_skip = run_batch_conversion(&ffmpeg, &[wav_info.clone()], &skip_opts, CancellationController::new(), |_| {});
    assert_eq!(s_skip.skipped, 1, "Skip policy failed");

    skip_opts.conflict_policy = ConflictPolicy::AutoRename;
    let s_ren = run_batch_conversion(&ffmpeg, &[wav_info.clone()], &skip_opts, CancellationController::new(), |_| {});
    assert_eq!(s_ren.succeeded, 1, "AutoRename policy failed");
    assert!(flac5_dir.join("source (1).flac").exists(), "AutoRename file missing");

    let mut custom_opts = skip_opts.clone();
    custom_opts.custom_stem_overrides.insert(wav_info.path.clone(), "custom_mix".into());
    let s_custom = run_batch_conversion(&ffmpeg, &[wav_info.clone()], &custom_opts, CancellationController::new(), |_| {});
    assert_eq!(s_custom.succeeded, 1, "Custom stem override failed");
    assert!(flac5_dir.join("custom_mix.flac").exists(), "custom_mix.flac missing");

    // 6. Smart auto-thread disk-heavy classification
    let mut heavy_opts = ConversionOptions::default();
    heavy_opts.format = OutputFormat::Wav;
    assert!(heavy_opts.is_disk_heavy());
    heavy_opts.format = OutputFormat::Aiff;
    assert!(heavy_opts.is_disk_heavy());
    heavy_opts.format = OutputFormat::Flac;
    heavy_opts.flac_level = Some("uncompressed".into());
    assert!(heavy_opts.is_disk_heavy());
    heavy_opts.flac_level = Some("5".into());
    assert!(!heavy_opts.is_disk_heavy());
    heavy_opts.format = OutputFormat::Mp3;
    assert!(!heavy_opts.is_disk_heavy());

    // 7. Skip files already in target format
    let mut same_fmt_opts = ConversionOptions::default();
    same_fmt_opts.format = OutputFormat::Flac;
    same_fmt_opts.skip_same_format = true;
    same_fmt_opts.output_mode = OutputMode::CustomFolder;
    same_fmt_opts.custom_folder = flac5_dir.to_string_lossy().to_string();
    assert!(
        zconv_core::engine::find_output_conflicts(&[flac5_info.clone()], &same_fmt_opts)
            .unwrap()
            .is_empty(),
        "skip_same_format should skip conflict check for FLAC->FLAC"
    );
    let s_same = run_batch_conversion(&ffmpeg, &[flac5_info], &same_fmt_opts, CancellationController::new(), |_| {});
    assert_eq!(s_same.skipped, 1, "skip_same_format should skip FLAC->FLAC");
    assert_eq!(s_same.succeeded, 0);

    // 8. High-precision resampling (96 kHz WAV -> 44.1 kHz 16-bit FLAC with triangular_hp dither)
    let src_96k = tmp.join("source_96k.wav");
    {
        let sr = 96000u32;
        let ch = 2u16;
        let bps = 16u16;
        let frames = sr as usize;
        let data_bytes = (frames * ch as usize * 2) as u32;
        let mut buf = Vec::with_capacity(44 + data_bytes as usize);
        buf.extend_from_slice(b"RIFF");
        buf.extend_from_slice(&(36 + data_bytes).to_le_bytes());
        buf.extend_from_slice(b"WAVEfmt ");
        buf.extend_from_slice(&16u32.to_le_bytes());
        buf.extend_from_slice(&1u16.to_le_bytes());
        buf.extend_from_slice(&ch.to_le_bytes());
        buf.extend_from_slice(&sr.to_le_bytes());
        buf.extend_from_slice(&(sr * ch as u32 * 2).to_le_bytes());
        buf.extend_from_slice(&(ch * 2).to_le_bytes());
        buf.extend_from_slice(&bps.to_le_bytes());
        buf.extend_from_slice(b"data");
        buf.extend_from_slice(&data_bytes.to_le_bytes());
        for i in 0..frames {
            let t = i as f32 / sr as f32;
            let s = (0.3 * (2.0 * std::f32::consts::PI * 1000.0 * t).sin() * 32767.0) as i16;
            buf.extend_from_slice(&s.to_le_bytes());
            buf.extend_from_slice(&s.to_le_bytes());
        }
        std::fs::write(&src_96k, buf).unwrap();
    }
    let info_96k = probe_path(&src_96k);
    let resample_dir = tmp.join("resample_44k");
    let mut rs_opts = ConversionOptions::default();
    rs_opts.format = OutputFormat::Flac;
    rs_opts.bit_depth = Some("16".into());
    rs_opts.sample_rate = Some(44100);
    rs_opts.output_mode = OutputMode::CustomFolder;
    rs_opts.custom_folder = resample_dir.to_string_lossy().to_string();
    let rs_summary = run_batch_conversion(&ffmpeg, &[info_96k], &rs_opts, CancellationController::new(), |_| {});
    assert_eq!(rs_summary.succeeded, 1, "96k -> 44.1k high-precision resample failed");
    let rs_out = probe_path(&resample_dir.join("source_96k.flac"));
    assert_eq!(rs_out.sample_rate_hz, 44100, "Expected resampled output rate 44100 Hz");

    let _ = std::fs::remove_dir_all(&tmp);
}
