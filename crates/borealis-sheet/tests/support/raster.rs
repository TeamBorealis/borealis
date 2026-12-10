//! Rasterising PDF pages with `pdftoppm` and comparing them with a tolerance (raster goldens).

use std::path::Path;
use std::process::Command;

pub const DPI: &str = "40";
/// A pixel differs when any channel moves by more than this.
pub const CHANNEL_TOLERANCE: i32 = 32;
/// Share of differing pixels allowed (0.5 %).
pub const MAX_DIFF_SHARE: f64 = 0.005;

pub struct Raster {
    pub w: usize,
    pub h: usize,
    pub rgb: Vec<u8>,
}

pub fn decode(bytes: &[u8]) -> Raster {
    let mut dec = png::Decoder::new(std::io::Cursor::new(bytes));
    dec.set_transformations(png::Transformations::EXPAND | png::Transformations::STRIP_16);
    let mut r = dec.read_info().expect("png header");
    let mut buf = vec![0; r.output_buffer_size().expect("png size")];
    let info = r.next_frame(&mut buf).expect("png frame");
    let n = info.color_type.samples();
    let rgb = buf[..info.buffer_size()]
        .chunks(n)
        .flat_map(|p| {
            if n >= 3 {
                [p[0], p[1], p[2]]
            } else {
                [p[0]; 3]
            }
        })
        .collect();
    Raster {
        w: info.width as usize,
        h: info.height as usize,
        rgb,
    }
}

pub fn pdftoppm_available() -> bool {
    Command::new("pdftoppm").arg("-v").output().is_ok()
}

pub fn rasterize(pdf: &Path, page: u32, out_prefix: &Path) -> Vec<u8> {
    let st = Command::new("pdftoppm")
        .args([
            "-png",
            "-r",
            DPI,
            "-f",
            &page.to_string(),
            "-l",
            &page.to_string(),
            "-singlefile",
        ])
        .arg(pdf)
        .arg(out_prefix)
        .status()
        .expect("pdftoppm runs");
    assert!(st.success(), "pdftoppm failed");
    std::fs::read(out_prefix.with_extension("png")).expect("png written")
}

/// Share of pixels whose channels differ by more than the tolerance (1.0 for a size mismatch).
pub fn diff_share(a: &Raster, b: &Raster) -> f64 {
    if (a.w, a.h) != (b.w, b.h) {
        return 1.0;
    }
    let bad = a
        .rgb
        .chunks(3)
        .zip(b.rgb.chunks(3))
        .filter(|(p, q)| {
            p.iter()
                .zip(q.iter())
                .any(|(x, y)| (i32::from(*x) - i32::from(*y)).abs() > CHANNEL_TOLERANCE)
        })
        .count();
    bad as f64 / (a.w * a.h) as f64
}
