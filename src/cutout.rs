//! Cutting the characters out of an episode picture, for Sticker Cut. Uses the anime
//! segmentation model isnet-anime (SkyTNT's anime-segmentation, Apache 2.0), run with tract.
//! The model is large (about 170 MB), so it's downloaded the first time it's needed, into the
//! app's data folder, rather than coming with the installer. Each picture is cut out once:
//! the result is kept next to the app's other data and used again.
use std::path::{Path, PathBuf};
use std::sync::{Mutex, OnceLock};
use tract_onnx::prelude::*;

type Model = std::sync::Arc<TypedRunnableModel>;

const SIZE: usize = 1024;
pub const MODEL_URL: &str = "https://github.com/danielgatis/rembg/releases/download/v0.0.0/isnet-anime.onnx";
/// the download is about 176 MB; anything much smaller is a failed download
const MODEL_MIN_BYTES: u64 = 150_000_000;

/// Where the model is kept (FTC_CUTOUT_MODEL points elsewhere, for tests)
pub fn model_path() -> PathBuf {
    if let Some(p) = std::env::var_os("FTC_CUTOUT_MODEL") {
        return PathBuf::from(p);
    }
    crate::paths::data_dir().join("models").join("isnet-anime.onnx")
}

pub fn model_ready() -> bool {
    std::fs::metadata(model_path()).map(|m| m.len() >= MODEL_MIN_BYTES).unwrap_or(false)
}

/// Download the model if it isn't there yet (one at a time, however many cards ask)
pub fn ensure_model() -> Result<PathBuf, String> {
    static DOWNLOADING: Mutex<()> = Mutex::new(());
    let path = model_path();
    let _one = DOWNLOADING.lock().unwrap_or_else(|e| e.into_inner());
    if model_ready() {
        return Ok(path);
    }
    if let Some(dir) = path.parent() {
        std::fs::create_dir_all(dir).map_err(|e| format!("can't make {}: {e}", dir.display()))?;
    }
    let part = path.with_extension("part");
    let resp = ureq::AgentBuilder::new()
        .timeout_connect(std::time::Duration::from_secs(15))
        .timeout(std::time::Duration::from_secs(1800))
        .user_agent(&format!("FlashTitleCards/{}", env!("CARGO_PKG_VERSION")))
        .build()
        .get(MODEL_URL)
        .call()
        .map_err(|e| format!("couldn't download the cut-out model (about 170 MB, needed once) – are you online? ({e})"))?;
    let mut file = std::fs::File::create(&part).map_err(|e| e.to_string())?;
    std::io::copy(&mut resp.into_reader(), &mut file).map_err(|e| format!("download stopped: {e}"))?;
    drop(file);
    let got = std::fs::metadata(&part).map(|m| m.len()).unwrap_or(0);
    if got < MODEL_MIN_BYTES {
        let _ = std::fs::remove_file(&part);
        return Err(format!("the cut-out model download was incomplete ({got} bytes)"));
    }
    std::fs::rename(&part, &path).map_err(|e| e.to_string())?;
    Ok(path)
}

fn model() -> Result<&'static Mutex<Model>, String> {
    static MODEL: OnceLock<Mutex<Model>> = OnceLock::new();
    if let Some(m) = MODEL.get() {
        return Ok(m);
    }
    let path = ensure_model()?;
    let m = tract_onnx::onnx()
        .model_for_path(&path)
        .and_then(|m| m.with_input_fact(0, f32::fact([1, 3, SIZE, SIZE]).into()))
        .and_then(|m| m.into_optimized())
        .and_then(|m| m.into_runnable())
        .map_err(|e| format!("couldn't load the cut-out model: {e}"))?;
    let _ = MODEL.set(Mutex::new(m));
    Ok(MODEL.get().unwrap())
}

/// How sure the model is, per pixel, that it's part of a character (0–255), at the picture's size
pub fn raw_mask(img: &image::DynamicImage) -> Result<image::GrayImage, String> {
    let m = model()?;
    let small = img.resize_exact(SIZE as u32, SIZE as u32, image::imageops::FilterType::Triangle).to_rgb8();
    let max = small.as_raw().iter().copied().max().unwrap_or(255).max(1) as f32;
    let mean = [0.485f32, 0.456, 0.406];
    let input: Tensor = tract_ndarray::Array4::from_shape_fn((1, 3, SIZE, SIZE), |(_, c, y, x)| {
        small.get_pixel(x as u32, y as u32)[c] as f32 / max - mean[c]
    })
    .into();
    let out = m.lock().unwrap_or_else(|e| e.into_inner()).run(tvec!(input.into())).map_err(|e| format!("cut-out failed: {e}"))?;
    let v = out[0].to_plain_array_view::<f32>().map_err(|e| e.to_string())?;
    let (lo, hi) = v.iter().fold((f32::MAX, f32::MIN), |(a, b), &x| (a.min(x), b.max(x)));
    let span = (hi - lo).max(1e-6);
    let mut m1024 = image::GrayImage::new(SIZE as u32, SIZE as u32);
    for (i, &x) in v.iter().enumerate() {
        let (y, xx) = (i / SIZE, i % SIZE);
        m1024.put_pixel(xx as u32, y as u32, image::Luma([(((x - lo) / span) * 255.0).round() as u8]));
    }
    Ok(image::imageops::resize(&m1024, img.width(), img.height(), image::imageops::FilterType::Triangle))
}

/// A picture's characters: the mask to cut them out with (white = character), and where they
/// are, as boxes (left, top, right, bottom) in shares of the picture
pub struct Cutout {
    pub mask: PathBuf,
    pub boxes: Vec<(f32, f32, f32, f32)>,
}

/// Keep the characters worth cutting out: with `everyone` false, only pieces at least a quarter
/// the size of the biggest; specks always go. None when nothing big enough is there (a dark or
/// empty frame: the card is drawn without a cut-out).
pub fn keep_parts(raw: &image::GrayImage, everyone: bool) -> Option<(image::GrayImage, Vec<(f32, f32, f32, f32)>)> {
    let (w, h) = raw.dimensions();
    // find the pieces on a small copy
    let (sw, sh) = (320u32, ((320 * h) / w.max(1)).max(1));
    let small = image::imageops::resize(raw, sw, sh, image::imageops::FilterType::Triangle);
    let on: Vec<bool> = small.pixels().map(|p| p[0] >= 128).collect();
    let mut label = vec![0u32; on.len()];
    let mut sizes: Vec<(usize, u32, u32, u32, u32)> = vec![(0, 0, 0, 0, 0)]; // (area, x0, y0, x1, y1)
    for start in 0..on.len() {
        if !on[start] || label[start] != 0 {
            continue;
        }
        let id = sizes.len() as u32;
        let mut stack = vec![start];
        label[start] = id;
        let mut s = (0usize, u32::MAX, u32::MAX, 0u32, 0u32);
        while let Some(i) = stack.pop() {
            let (x, y) = ((i as u32) % sw, (i as u32) / sw);
            s.0 += 1;
            s.1 = s.1.min(x);
            s.2 = s.2.min(y);
            s.3 = s.3.max(x);
            s.4 = s.4.max(y);
            let mut push = |nx: i64, ny: i64| {
                if nx >= 0 && ny >= 0 && (nx as u32) < sw && (ny as u32) < sh {
                    let j = ny as usize * sw as usize + nx as usize;
                    if on[j] && label[j] == 0 {
                        label[j] = id;
                        stack.push(j);
                    }
                }
            };
            let (x, y) = (x as i64, y as i64);
            push(x - 1, y);
            push(x + 1, y);
            push(x, y - 1);
            push(x, y + 1);
        }
        sizes.push(s);
    }
    let biggest = sizes.iter().map(|s| s.0).max().unwrap_or(0);
    let total = (sw * sh) as usize;
    // a real character covers at least 3% of the frame
    if biggest * 100 < total * 3 {
        return None;
    }
    let min = if everyone { (total / 200).max(1) } else { (biggest / 4).max(total / 200).max(1) };
    let kept: Vec<bool> = sizes.iter().map(|s| s.0 >= min).collect();
    let mut boxes = Vec::new();
    for (i, s) in sizes.iter().enumerate().skip(1) {
        if kept[i] {
            boxes.push((s.1 as f32 / sw as f32, s.2 as f32 / sh as f32, (s.3 + 1) as f32 / sw as f32, (s.4 + 1) as f32 / sh as f32));
        }
    }
    let keep_small = image::GrayImage::from_fn(sw, sh, |x, y| {
        let l = label[(y * sw + x) as usize] as usize;
        image::Luma([if l != 0 && kept[l] { 255 } else { 0 }])
    });
    // grow the kept pieces a little (so soft edges aren't cut off), back at full size
    let grown = image::imageops::resize(&imageproc_dilate(&keep_small), w, h, image::imageops::FilterType::Triangle);
    let mask = image::GrayImage::from_fn(w, h, |x, y| {
        let k = grown.get_pixel(x, y)[0] as u32;
        image::Luma([((raw.get_pixel(x, y)[0] as u32 * k) / 255) as u8])
    });
    Some((mask, boxes))
}

/// A 1-pixel grow of a small black-and-white picture
fn imageproc_dilate(m: &image::GrayImage) -> image::GrayImage {
    let (w, h) = m.dimensions();
    image::GrayImage::from_fn(w, h, |x, y| {
        let mut v = 0u8;
        for dy in -1i64..=1 {
            for dx in -1i64..=1 {
                let (nx, ny) = (x as i64 + dx, y as i64 + dy);
                if nx >= 0 && ny >= 0 && (nx as u32) < w && (ny as u32) < h {
                    v = v.max(m.get_pixel(nx as u32, ny as u32)[0]);
                }
            }
        }
        image::Luma([v])
    })
}

/// The characters cut out of `picture`, worked out once and kept (in the data folder's
/// cutouts\ folder, named after the picture and when it last changed)
pub fn for_picture(picture: &Path, everyone: bool) -> Result<Option<Cutout>, String> {
    let meta = std::fs::metadata(picture).map_err(|e| format!("{}: {e}", picture.display()))?;
    let stamp = meta.modified().ok().and_then(|t| t.duration_since(std::time::UNIX_EPOCH).ok()).map(|d| d.as_secs()).unwrap_or(0);
    let mut hasher = std::collections::hash_map::DefaultHasher::new();
    std::hash::Hash::hash(&picture.to_string_lossy(), &mut hasher);
    let key = format!("{:016x}-{stamp}-{}", std::hash::Hasher::finish(&hasher), if everyone { "all" } else { "main" });
    let dir = crate::paths::data_dir().join("cutouts");
    let _ = std::fs::create_dir_all(&dir);
    let mask_path = dir.join(format!("{key}.png"));
    let boxes_path = dir.join(format!("{key}.json"));
    let none_path = dir.join(format!("{key}.none"));
    if none_path.exists() {
        return Ok(None);
    }
    if mask_path.exists() {
        if let Some(boxes) = std::fs::read_to_string(&boxes_path).ok().and_then(|s| serde_json::from_str(&s).ok()) {
            return Ok(Some(Cutout { mask: mask_path, boxes }));
        }
    }
    let img = image::open(picture).map_err(|e| format!("{}: {e}", picture.display()))?;
    // the raw cut-out is shared by "main" and "everyone"
    let raw_path = dir.join(format!("{:016x}-{stamp}-raw.png", std::hash::Hasher::finish(&hasher)));
    let raw = match image::open(&raw_path) {
        Ok(r) => r.to_luma8(),
        Err(_) => {
            let r = raw_mask(&img)?;
            let _ = r.save(&raw_path);
            r
        }
    };
    match keep_parts(&raw, everyone) {
        Some((mask, boxes)) => {
            mask.save(&mask_path).map_err(|e| e.to_string())?;
            let _ = std::fs::write(&boxes_path, serde_json::to_string(&boxes).unwrap_or_default());
            Ok(Some(Cutout { mask: mask_path, boxes }))
        }
        None => {
            let _ = std::fs::write(&none_path, "");
            Ok(None)
        }
    }
}

/// The side away from the characters, for the title: "left" or "right" (whichever half has
/// less of them)
pub fn clear_side(boxes: &[(f32, f32, f32, f32)]) -> &'static str {
    let (mut l, mut r) = (0f32, 0f32);
    for &(x0, y0, x1, y1) in boxes {
        let h = y1 - y0;
        l += (x1.min(0.5) - x0.min(0.5)).max(0.0) * h;
        r += (x1.max(0.5) - x0.max(0.5)).max(0.0) * h;
    }
    if l <= r { "left" } else { "right" }
}

/// Where the title goes clear of the characters: the centre of the title's box as an offset
/// from the middle of a 3200×1800 card. Looks at every spot for a box `w`×`h` (shares of the
/// card) and takes the one covering least of them, a little in favour of the middle height.
pub fn clear_spot(mask: &Path, w: f32, h: f32) -> Option<(i64, i64)> {
    let m = image::open(mask).ok()?.to_luma8();
    let (gw, gh) = (64u32, 36u32);
    let g = image::imageops::resize(&m, gw, gh, image::imageops::FilterType::Triangle);
    let cov = |x0: u32, y0: u32, x1: u32, y1: u32| -> f32 {
        let mut t = 0u32;
        let mut n = 0u32;
        for y in y0..y1 {
            for x in x0..x1 {
                t += g.get_pixel(x, y)[0] as u32;
                n += 1;
            }
        }
        if n == 0 { 1.0 } else { t as f32 / (n as f32 * 255.0) }
    };
    let (bw, bh) = (((w * gw as f32) as u32).clamp(4, gw - 2), ((h * gh as f32) as u32).clamp(3, gh - 2));
    let margin = 3u32;
    let mut best: Option<(f32, u32, u32)> = None;
    for y0 in margin..=(gh - bh - margin).max(margin) {
        for x0 in margin..=(gw - bw - margin).max(margin) {
            let c = cov(x0, y0, x0 + bw, y0 + bh);
            let cy = (y0 as f32 + bh as f32 / 2.0) / gh as f32;
            let cost = c + (cy - 0.5).abs() * 0.08;
            if best.map(|b| cost < b.0).unwrap_or(true) {
                best = Some((cost, x0, y0));
            }
        }
    }
    let (_, x0, y0) = best?;
    let cx = (x0 as f32 + bw as f32 / 2.0) / gw as f32;
    let cy = (y0 as f32 + bh as f32 / 2.0) / gh as f32;
    Some((((cx - 0.5) * 3200.0) as i64, ((cy - 0.5) * 1800.0) as i64))
}
