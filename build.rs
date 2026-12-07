//! Embeds the Winamp Craft icon (a gold lightning bolt on a dark rounded tile) into the Windows
//! program, so Start, the taskbar, File Explorer and Apps & features show it. The icon is drawn
//! here and written as a compiled resource (.res) that the Microsoft linker takes directly, so no
//! resource compiler or extra crate is needed.
use std::{env, fs, path::PathBuf};

const SIZES: [u32; 9] = [16, 20, 24, 32, 40, 48, 64, 128, 256];

fn inside(poly: &[(f32, f32)], x: f32, y: f32) -> bool {
    let mut inside = false;
    let mut j = poly.len() - 1;
    for i in 0..poly.len() {
        let (ax, ay) = poly[i];
        let (bx, by) = poly[j];
        if (ay > y) != (by > y) && x < (bx - ax) * (y - ay) / (by - ay) + ax { inside = !inside; }
        j = i;
    }
    inside
}

/// Straight (non-premultiplied) BGRA, top row first.
fn draw(size: u32) -> Vec<u8> {
    let bolt = [(0.58, 0.14), (0.27, 0.53), (0.46, 0.53), (0.34, 0.87), (0.76, 0.43), (0.56, 0.43), (0.72, 0.14)];
    let radius = 0.2;
    let samples = 4;
    let mut out = Vec::with_capacity((size * size * 4) as usize);
    for y in 0..size {
        for x in 0..size {
            let (mut tile, mut gold) = (0u32, 0u32);
            for sy in 0..samples {
                for sx in 0..samples {
                    let px = (x as f32 + (sx as f32 + 0.5) / samples as f32) / size as f32;
                    let py = (y as f32 + (sy as f32 + 0.5) / samples as f32) / size as f32;
                    // Rounded square tile with a small margin.
                    let (m, r) = (0.04, radius);
                    let cx = px.clamp(m + r, 1. - m - r);
                    let cy = py.clamp(m + r, 1. - m - r);
                    if (px - cx).powi(2) + (py - cy).powi(2) <= r * r && px >= m && px <= 1. - m && py >= m && py <= 1. - m {
                        tile += 1;
                        if inside(&bolt, px, py) { gold += 1; }
                    }
                }
            }
            let n = (samples * samples) as f32;
            let (t, g) = (tile as f32 / n, gold as f32 / n);
            // Dark navy tile, gold bolt (the player's own palette).
            let tile_rgb = [56.0, 37.0, 37.0];
            let gold_rgb = [58.0, 186.0, 246.0];
            let mix = if t > 0. { g / t } else { 0. };
            let bgr: Vec<u8> = (0..3).map(|i| (tile_rgb[i] * (1. - mix) + gold_rgb[i] * mix) as u8).collect();
            out.extend([bgr[0], bgr[1], bgr[2], (t * 255.) as u8]);
        }
    }
    out
}

/// One icon image in the .ico/.res "BMP" form: header, bottom-up BGRA, empty AND mask.
fn image(size: u32) -> Vec<u8> {
    let pixels = draw(size);
    let mask_row = size.div_ceil(32) * 4;
    let mut b = Vec::new();
    for v in [40u32, size, size * 2] { b.extend(v.to_le_bytes()); }
    b.extend(1u16.to_le_bytes());
    b.extend(32u16.to_le_bytes());
    for v in [0u32, size * size * 4 + mask_row * size, 0, 0, 0, 0] { b.extend(v.to_le_bytes()); }
    for row in (0..size).rev() { b.extend(&pixels[(row * size * 4) as usize..((row + 1) * size * 4) as usize]); }
    b.extend(std::iter::repeat_n(0u8, (mask_row * size) as usize));
    b
}

/// A resource entry with numeric type and name, as in a compiled .res file.
fn resource(out: &mut Vec<u8>, kind: u16, id: u16, flags: u16, data: &[u8]) {
    out.extend((data.len() as u32).to_le_bytes());
    out.extend(32u32.to_le_bytes());
    for v in [0xFFFFu16, kind, 0xFFFF, id] { out.extend(v.to_le_bytes()); }
    out.extend(0u32.to_le_bytes());
    out.extend(flags.to_le_bytes());
    out.extend(0x0409u16.to_le_bytes());
    out.extend(0u32.to_le_bytes());
    out.extend(0u32.to_le_bytes());
    out.extend(data);
    while out.len() % 4 != 0 { out.push(0); }
}

fn main() {
    println!("cargo:rerun-if-changed=build.rs");
    let target = env::var("TARGET").unwrap_or_default();
    let out_dir = PathBuf::from(env::var("OUT_DIR").unwrap());
    let mut res = Vec::new();
    resource(&mut res, 0, 0, 0, &[]); // the empty entry every .res file starts with
    let mut group = Vec::new();
    group.extend(0u16.to_le_bytes());
    group.extend(1u16.to_le_bytes());
    group.extend((SIZES.len() as u16).to_le_bytes());
    let mut ico = Vec::new(); // the same images as a standalone .ico for the installer
    let mut ico_images = Vec::new();
    for (i, size) in SIZES.iter().enumerate() {
        let data = image(*size);
        resource(&mut res, 3, i as u16 + 1, 0x1010, &data);
        let dim = if *size >= 256 { 0 } else { *size as u8 };
        group.extend([dim, dim, 0, 0]);
        group.extend(1u16.to_le_bytes());
        group.extend(32u16.to_le_bytes());
        group.extend((data.len() as u32).to_le_bytes());
        group.extend((i as u16 + 1).to_le_bytes());
        ico_images.push((dim, data));
    }
    resource(&mut res, 14, 1, 0x1030, &group);
    let res_path = out_dir.join("winamp-craft-icon.res");
    fs::write(&res_path, &res).expect("write icon resource");

    ico.extend([0, 0, 1, 0]);
    ico.extend((ico_images.len() as u16).to_le_bytes());
    let mut offset = 6 + 16 * ico_images.len() as u32;
    for (dim, data) in &ico_images {
        ico.extend([*dim, *dim, 0, 0]);
        ico.extend(1u16.to_le_bytes());
        ico.extend(32u16.to_le_bytes());
        ico.extend((data.len() as u32).to_le_bytes());
        ico.extend(offset.to_le_bytes());
        offset += data.len() as u32;
    }
    for (_, data) in &ico_images { ico.extend(data); }
    let manifest = PathBuf::from(env::var("CARGO_MANIFEST_DIR").unwrap());
    let _ = fs::create_dir_all(manifest.join("assets"));
    let _ = fs::write(manifest.join("assets").join("winamp-craft.ico"), &ico);

    if target.contains("windows") && target.contains("msvc") {
        println!("cargo:rustc-link-arg-bins={}", res_path.display());
    }
}
