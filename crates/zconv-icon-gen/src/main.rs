use std::fs::{self, File};
use std::io::{BufReader, BufWriter};
use std::path::{Path, PathBuf};

fn render_svg(tree: &resvg::usvg::Tree, size: u32) -> tiny_skia::Pixmap {
    let mut pixmap = tiny_skia::Pixmap::new(size, size).expect("failed to allocate pixmap");
    let svg_size = tree.size();
    let sx = size as f32 / svg_size.width();
    let sy = size as f32 / svg_size.height();
    let transform = tiny_skia::Transform::from_scale(sx, sy);
    resvg::render(tree, transform, &mut pixmap.as_mut());
    pixmap
}

fn save_png(pixmap: &tiny_skia::Pixmap, path: &Path) {
    if let Some(parent) = path.parent() {
        fs::create_dir_all(parent).expect("failed to create icon dir");
    }
    pixmap.save_png(path).expect("failed to save png");
    println!("Generated {}", path.display());
}

fn compress_ffmpeg(input: &Path, output: &Path) {
    if let Some(parent) = output.parent() {
        fs::create_dir_all(parent).expect("failed to create output dir");
    }
    let in_file = File::open(input).expect("failed to open ffmpeg input");
    let in_len = in_file.metadata().expect("failed to stat input").len();
    let mut reader = BufReader::new(in_file);

    let out_file = File::create(output).expect("failed to create zst output");
    let writer = BufWriter::new(out_file);
    let mut encoder = zstd::stream::Encoder::new(writer, 19).expect("failed to init zstd encoder");
    std::io::copy(&mut reader, &mut encoder).expect("failed to compress ffmpeg");
    let inner = encoder.finish().expect("failed to finish zstd stream");
    drop(inner);

    let out_len = fs::metadata(output).expect("failed to stat output").len();
    println!(
        "Compressed {} ({:.2} MB) -> {} ({:.2} MB, {:.1}%)",
        input.display(),
        in_len as f64 / (1024.0 * 1024.0),
        output.display(),
        out_len as f64 / (1024.0 * 1024.0),
        (out_len as f64 / in_len as f64) * 100.0
    );
}

fn main() {
    let args: Vec<String> = std::env::args().skip(1).collect();
    if args.len() == 3 && args[0] == "--compress-ffmpeg" {
        compress_ffmpeg(Path::new(&args[1]), Path::new(&args[2]));
        return;
    }

    let svg_path = PathBuf::from("assets/zconverter-logo.svg");
    let svg_data = fs::read(&svg_path).expect("failed to read assets/zconverter-logo.svg");
    let opts = resvg::usvg::Options::default();
    let tree = resvg::usvg::Tree::from_data(&svg_data, &opts).expect("failed to parse SVG");

    let icons_dir = PathBuf::from("src-tauri/icons");
    let msix_assets_dir = PathBuf::from("packaging/sparse-msix/Assets");

    // High-resolution showcase logo (1024x1024)
    let p1024 = render_svg(&tree, 1024);
    save_png(&p1024, Path::new("assets/zconverter-logo-1024.png"));

    // Standard Tauri icons
    let p32 = render_svg(&tree, 32);
    let p128 = render_svg(&tree, 128);
    let p256 = render_svg(&tree, 256);

    save_png(&p32, &icons_dir.join("32x32.png"));
    save_png(&p128, &icons_dir.join("128x128.png"));
    save_png(&p256, &icons_dir.join("128x128@2x.png"));
    save_png(&p256, &icons_dir.join("icon.png"));

    // Multi-size ICO (16, 24, 32, 48, 64, 128, 256)
    let mut icon_dir = ico::IconDir::new(ico::ResourceType::Icon);
    for &size in &[16u32, 24, 32, 48, 64, 128, 256] {
        let pm = render_svg(&tree, size);
        // tiny-skia stores premultiplied RGBA; convert to straight RGBA for ICO
        let mut rgba = pm.data().to_vec();
        for px in rgba.chunks_exact_mut(4) {
            let a = px[3] as u16;
            if a > 0 && a < 255 {
                px[0] = ((px[0] as u16 * 255 + a / 2) / a).min(255) as u8;
                px[1] = ((px[1] as u16 * 255 + a / 2) / a).min(255) as u8;
                px[2] = ((px[2] as u16 * 255 + a / 2) / a).min(255) as u8;
            }
        }
        let img = ico::IconImage::from_rgba_data(size, size, rgba);
        icon_dir.add_entry(ico::IconDirEntry::encode(&img).expect("failed to encode ico entry"));
    }
    let ico_path = icons_dir.join("icon.ico");
    let ico_file = fs::File::create(&ico_path).expect("failed to create icon.ico");
    icon_dir.write(ico_file).expect("failed to write icon.ico");
    println!("Generated {}", ico_path.display());

    // Sparse MSIX assets
    save_png(&render_svg(&tree, 50), &msix_assets_dir.join("StoreLogo.png"));
    save_png(&render_svg(&tree, 44), &msix_assets_dir.join("Square44x44Logo.png"));
    save_png(&render_svg(&tree, 150), &msix_assets_dir.join("Square150x150Logo.png"));
}
