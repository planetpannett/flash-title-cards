//! Cutting the characters out of an episode picture, for Sticker Cut, with one of two models run
//! with tract: for anime, isnet-anime (SkyTNT's anime-segmentation, Apache 2.0); for real
//! people, u2net_human_seg (U²-Net, Apache 2.0). Each is about 170 MB, so it's downloaded the
//! first time it's needed, into the app's data folder, rather than coming with the installer.
//! Each picture is cut out once: the result is kept and used again.
use std::path::{Path, PathBuf};
use std::sync::{Mutex, OnceLock};
use tract_onnx::prelude::*;

type Model = std::sync::Arc<TypedRunnableModel>;

/// Which cut-out model: drawn characters or real people
#[derive(Clone, Copy, Debug, PartialEq, Eq, Hash)]
pub enum Kind {
    Anime,
    People,
}

impl Kind {
    /// The other model, tried when this one finds nobody
    pub fn other(self) -> Kind {
        match self {
            Kind::Anime => Kind::People,
            Kind::People => Kind::Anime,
        }
    }
    /// "anime" or "people"; "auto" (or anything else) goes by the Plex library's name
    pub fn choose(setting: &str, library: &str) -> Kind {
        match setting.trim().to_lowercase().as_str() {
            "anime" => Kind::Anime,
            "people" | "real people" => Kind::People,
            _ if library.to_lowercase().contains("anime") => Kind::Anime,
            _ => Kind::People,
        }
    }
    fn file(self) -> &'static str {
        match self {
            Kind::Anime => "isnet-anime.onnx",
            Kind::People => "u2net_human_seg.onnx",
        }
    }
    fn url(self) -> String {
        format!("https://github.com/danielgatis/rembg/releases/download/v0.0.0/{}", self.file())
    }
    pub(crate) fn size(self) -> usize {
        match self {
            Kind::Anime => 1024,
            Kind::People => 320,
        }
    }
    fn std(self) -> [f32; 3] {
        match self {
            Kind::Anime => [1.0, 1.0, 1.0],
            Kind::People => [0.229, 0.224, 0.225],
        }
    }
    fn name(self) -> &'static str {
        match self {
            Kind::Anime => "anime",
            Kind::People => "people",
        }
    }
}

/// each download is about 170 MB; anything much smaller is a failed download
const MODEL_MIN_BYTES: u64 = 150_000_000;

/// Where a model is kept (FTC_MODELS_DIR points elsewhere, for tests)
pub fn model_path(kind: Kind) -> PathBuf {
    let dir = std::env::var_os("FTC_MODELS_DIR").map(PathBuf::from).unwrap_or_else(|| crate::paths::data_dir().join("models"));
    dir.join(kind.file())
}

pub fn model_ready(kind: Kind) -> bool {
    std::fs::metadata(model_path(kind)).map(|m| m.len() >= MODEL_MIN_BYTES).unwrap_or(false)
}

/// Download a model if it isn't there yet (one at a time, however many cards ask)
pub fn ensure_model(kind: Kind) -> Result<PathBuf, String> {
    static DOWNLOADING: Mutex<()> = Mutex::new(());
    let path = model_path(kind);
    let _one = DOWNLOADING.lock().unwrap_or_else(|e| e.into_inner());
    if model_ready(kind) {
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
        .get(&kind.url())
        .call()
        .map_err(|e| format!("couldn't download the {} cut-out model (about 170 MB, needed once) – are you online? ({e})", kind.name()))?;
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

fn model(kind: Kind) -> Result<&'static Mutex<Model>, String> {
    static ANIME: OnceLock<Mutex<Model>> = OnceLock::new();
    static PEOPLE: OnceLock<Mutex<Model>> = OnceLock::new();
    let cell = match kind {
        Kind::Anime => &ANIME,
        Kind::People => &PEOPLE,
    };
    if let Some(m) = cell.get() {
        return Ok(m);
    }
    let path = ensure_model(kind)?;
    let size = kind.size();
    let m = tract_onnx::onnx()
        .model_for_path(&path)
        .and_then(|m| m.with_input_fact(0, f32::fact([1, 3, size, size]).into()))
        .and_then(|m| m.into_optimized())
        .and_then(|m| m.into_runnable())
        .map_err(|e| format!("couldn't load the cut-out model: {e}"))?;
    let _ = cell.set(Mutex::new(m));
    Ok(cell.get().unwrap())
}

/// How sure the model is, per pixel, that it's part of a character (0–255), at the picture's
/// size. Live action is looked at twice, as it is and mirrored, and the two averaged: steadier
/// than either alone.
pub fn raw_mask(img: &image::DynamicImage, kind: Kind) -> Result<image::GrayImage, String> {
    let a = raw_mask_once(img, kind)?;
    // the anime model is used just as imgutils uses it: one look
    if kind == Kind::Anime {
        return Ok(a);
    }
    let b = image::imageops::flip_horizontal(&raw_mask_once(&img.fliph(), kind)?);
    Ok(image::GrayImage::from_fn(a.width(), a.height(), |x, y| image::Luma([((a.get_pixel(x, y)[0] as u16 + b.get_pixel(x, y)[0] as u16) / 2) as u8])))
}

/// One look. The picture is fed in the way each model was made to be used:
/// - anime (isnetis): as imgutils and the model's author do – scaled to fit 1024 with its shape
///   kept, padded with black to a square, plain 0–1 values
/// - people (U²-Net): stretched to 320×320, scaled by its brightest value, less ImageNet's mean,
///   over its spread
fn raw_mask_once(img: &image::DynamicImage, kind: Kind) -> Result<image::GrayImage, String> {
    let size = kind.size() as u32;
    let n = size as usize;
    let (w0, h0) = (img.width().max(1), img.height().max(1));
    // where the picture sits in the model's square
    let (w, h, px, py) = match kind {
        Kind::Anime => {
            let (w, h) = if h0 > w0 { ((size as u64 * w0 as u64 / h0 as u64) as u32, size) } else { (size, (size as u64 * h0 as u64 / w0 as u64) as u32) };
            (w.max(1), h.max(1), (size - w.max(1)) / 2, (size - h.max(1)) / 2)
        }
        Kind::People => (size, size, 0, 0),
    };
    let small = img.resize_exact(w, h, image::imageops::FilterType::Triangle).to_rgb8();
    // the picture as the model takes it: three planes (red, green, blue) of size × size
    let mut input = vec![0f32; 3 * n * n];
    match kind {
        Kind::Anime => {
            for y in 0..h {
                for x in 0..w {
                    let p = small.get_pixel(x, y);
                    for c in 0..3 {
                        input[c * n * n + (y + py) as usize * n + (x + px) as usize] = p[c] as f32 / 255.0;
                    }
                }
            }
        }
        Kind::People => {
            let max = small.as_raw().iter().copied().max().unwrap_or(255).max(1) as f32;
            let (mean, std) = ([0.485f32, 0.456, 0.406], kind.std());
            for y in 0..h {
                for x in 0..w {
                    let p = small.get_pixel(x, y);
                    for c in 0..3 {
                        input[c * n * n + y as usize * n + x as usize] = (p[c] as f32 / max - mean[c]) / std[c];
                    }
                }
            }
        }
    }
    let started = std::time::Instant::now();
    let (v, on) = match rt::run(kind, &input) {
        Some(Ok(v)) => v,
        Some(Err(e)) => return Err(e),
        // ONNX Runtime isn't there (or failed to start): tract, on the processor
        None => {
            let m = model(kind)?;
            let t: Tensor = tract_ndarray::Array4::from_shape_vec((1, 3, n, n), input).map_err(|e| e.to_string())?.into();
            let out = m.lock().unwrap_or_else(|e| e.into_inner()).run(tvec!(t.into())).map_err(|e| format!("cut-out failed: {e}"))?;
            let v = out[0].to_plain_array_view::<f32>().map_err(|e| e.to_string())?;
            (v.as_slice().map(|s| s.to_vec()).unwrap_or_default(), Device::Tract)
        }
    };
    rt::note_run(on, started.elapsed().as_secs_f64());
    if v.len() < n * n {
        return Err("the cut-out model gave back too little".into());
    }
    // the model's own certainty (0–1), not stretched: where it's unsure everywhere the cut-out
    // stays faint and is treated as nobody found
    let crop = image::GrayImage::from_fn(w, h, |x, y| {
        let i = (y + py) as usize * n + (x + px) as usize;
        image::Luma([(v[i].clamp(0.0, 1.0) * 255.0).round() as u8])
    });
    Ok(image::imageops::resize(&crop, w0, h0, image::imageops::FilterType::Triangle))
}

/// Where the last cut-out ran
#[derive(Clone, Copy, PartialEq, Debug)]
pub enum Device {
    /// the graphics card (ONNX Runtime with DirectML)
    Gpu,
    /// the processor, with ONNX Runtime
    Cpu,
    /// the processor, with tract (when ONNX Runtime isn't there)
    Tract,
}

/// ONNX Runtime: loaded from the DLLs beside the app (FTC_ORT_LIB to point elsewhere), a
/// session per model; on the graphics card when Settings say so and it can be used, else on the
/// processor
pub mod rt {
    use super::{Device, Kind};
    use std::sync::atomic::{AtomicBool, Ordering};
    use std::sync::{Mutex, OnceLock};

    static WANT_GPU: AtomicBool = AtomicBool::new(true);
    /// what happened last: where it ran, how long it took, and why the graphics card wasn't used
    static STATUS: Mutex<Option<(Device, f64)>> = Mutex::new(None);
    static GPU_NOTE: Mutex<Option<String>> = Mutex::new(None);

    /// Settings → Cut-outs run on (true = the graphics card)
    pub fn set_gpu(on: bool) {
        if WANT_GPU.swap(on, Ordering::Relaxed) != on {
            // the sessions are made again for the other device
            if let Ok(mut s) = sessions().lock() {
                s.clear();
            }
        }
    }

    pub fn note_run(on: Device, secs: f64) {
        if let Ok(mut s) = STATUS.lock() {
            *s = Some((on, secs));
        }
    }

    /// Where the last cut-out ran and how long it took, and a note if the graphics card was
    /// asked for but couldn't be used
    pub fn status() -> (Option<(Device, f64)>, Option<String>) {
        (STATUS.lock().ok().and_then(|s| *s), GPU_NOTE.lock().ok().and_then(|s| s.clone()))
    }

    fn lib_path() -> std::path::PathBuf {
        if let Some(p) = std::env::var_os("FTC_ORT_LIB") {
            return p.into();
        }
        let dir = std::env::current_exe().ok().and_then(|e| e.parent().map(|p| p.to_path_buf())).unwrap_or_default();
        dir.join(if cfg!(windows) { "onnxruntime.dll" } else { "libonnxruntime.so" })
    }

    fn env() -> Option<&'static ort::environment::Environment> {
        static ENV: OnceLock<Option<ort::environment::Environment>> = OnceLock::new();
        ENV.get_or_init(|| {
            let lib = lib_path();
            if !lib.exists() {
                return None;
            }
            ort::init_from(&lib).ok()?.with_name("flash-title-cards").build().ok()
        })
        .as_ref()
    }

    type Sessions = std::collections::HashMap<Kind, (ort::session::Session, Device)>;
    fn sessions() -> &'static Mutex<Sessions> {
        static S: OnceLock<Mutex<Sessions>> = OnceLock::new();
        S.get_or_init(|| Mutex::new(Default::default()))
    }

    /// Run a model on one picture (`input`: 1×3×size×size). None when ONNX Runtime isn't
    /// there, so tract is used instead.
    pub fn run(kind: Kind, input: &[f32]) -> Option<Result<(Vec<f32>, Device), String>> {
        let env = env()?;
        let mut all = sessions().lock().ok()?;
        if !all.contains_key(&kind) {
            let path = match super::ensure_model(kind) {
                Ok(p) => p,
                Err(e) => return Some(Err(e)),
            };
            let mut made = None;
            if WANT_GPU.load(Ordering::Relaxed) {
                let s = ort::session::Session::builder(env)
                    .and_then(|b| Ok(b.with_execution_providers([ort::ep::DirectML::default().build().error_on_failure()])?))
                    .and_then(|mut b| b.commit_from_file(&path));
                match s {
                    Ok(s) => {
                        made = Some((s, Device::Gpu));
                        *GPU_NOTE.lock().unwrap() = None;
                    }
                    Err(e) => *GPU_NOTE.lock().unwrap() = Some(format!("{e}")),
                }
            }
            if made.is_none() {
                match ort::session::Session::builder(env).and_then(|mut b| b.commit_from_file(&path)) {
                    Ok(s) => made = Some((s, Device::Cpu)),
                    Err(_) => return None,
                }
            }
            all.insert(kind, made?);
        }
        let (session, on) = all.get_mut(&kind)?;
        let on = *on;
        let size = kind.size();
        let name = session.inputs().first().map(|i| i.name().to_string()).unwrap_or_else(|| "img".into());
        let r = (|| -> Result<Vec<f32>, String> {
            let t = ort::value::Tensor::from_array(([1usize, 3, size, size], input.to_vec())).map_err(|e| e.to_string())?;
            let out = session.run(ort::inputs![name.as_str() => t]).map_err(|e| format!("cut-out failed: {e}"))?;
            let (_, data) = out[0].try_extract_tensor::<f32>().map_err(|e| e.to_string())?;
            Ok(data.to_vec())
        })();
        Some(r.map(|v| (v, on)))
    }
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
    // fainter parts count too, and small holes and gaps are filled (grow, then shrink back)
    let firm = image::GrayImage::from_fn(sw, sh, |x, y| image::Luma([if small.get_pixel(x, y)[0] >= 90 { 255 } else { 0 }]));
    let closed = shrink(&grow(&grow(&grow(&firm))), 3);
    let on: Vec<bool> = closed.pixels().map(|p| p[0] >= 128).collect();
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
    // the biggest piece must be one the model is sure of
    if let Some(big) = (1..sizes.len()).max_by_key(|&i| sizes[i].0) {
        let (mut t, mut n) = (0u64, 0u64);
        for (i, &l) in label.iter().enumerate() {
            if l as usize == big {
                t += small.as_raw()[i] as u64;
                n += 1;
            }
        }
        if n == 0 || t / n < 150 {
            return None;
        }
    }
    let min = if everyone { (total / 200).max(1) } else { (biggest * 15 / 100).max(total / 200).max(1) };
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
        let r = raw.get_pixel(x, y)[0] as u32;
        image::Luma([((r * k) / 255) as u8])
    });
    Some((mask, boxes))
}

fn grow(m: &image::GrayImage) -> image::GrayImage {
    imageproc_dilate(m)
}

/// `n` 1-pixel shrinks of a small black-and-white picture
fn shrink(m: &image::GrayImage, n: usize) -> image::GrayImage {
    let mut out = m.clone();
    for _ in 0..n {
        let inv = image::GrayImage::from_fn(out.width(), out.height(), |x, y| image::Luma([255 - out.get_pixel(x, y)[0]]));
        let g = imageproc_dilate(&inv);
        out = image::GrayImage::from_fn(g.width(), g.height(), |x, y| image::Luma([255 - g.get_pixel(x, y)[0]]));
    }
    out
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
pub fn for_picture(picture: &Path, everyone: bool, kind: Kind) -> Result<Option<Cutout>, String> {
    // a cut-out fixed by hand (Move text → Cut-out) wins over the one found
    if let Some((mask, none)) = hand_paths(picture) {
        if none.exists() {
            return Ok(None);
        }
        if mask.exists() {
            let boxes = std::fs::read_to_string(mask.with_extension("json")).ok().and_then(|s| serde_json::from_str(&s).ok());
            let boxes = match boxes {
                Some(b) => b,
                None => boxes_of(&image::open(&mask).map_err(|e| e.to_string())?.to_luma8()),
            };
            return Ok(Some(Cutout { mask, boxes }));
        }
    }
    let meta = std::fs::metadata(picture).map_err(|e| format!("{}: {e}", picture.display()))?;
    let stamp = meta.modified().ok().and_then(|t| t.duration_since(std::time::UNIX_EPOCH).ok()).map(|d| d.as_secs()).unwrap_or(0);
    let mut hasher = std::collections::hash_map::DefaultHasher::new();
    std::hash::Hash::hash(&picture.to_string_lossy(), &mut hasher);
    let key = format!("{:016x}-{stamp}-{}-v2-{}", std::hash::Hasher::finish(&hasher), kind.name(), if everyone { "all" } else { "main" });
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
    let raw_path = dir.join(format!("{:016x}-{stamp}-{}-v2-raw.png", std::hash::Hasher::finish(&hasher), kind.name()));
    let raw = match image::open(&raw_path) {
        Ok(r) => r.to_luma8(),
        Err(_) => {
            let r = raw_mask(&img, kind)?;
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
/// from the middle of a 3200×1800 card, and how much of the box is on them (0–1). Looks at every
/// spot for a box `w`×`h` (shares of the card) with its centre between `from` and `to` across
/// and in one of the `allowed` places (any, if none are given),
/// and takes the one covering least of them, a little in favour of the middle height.
pub fn clear_spot(mask: &Path, boxes: &[(f32, f32, f32, f32)], w: f32, h: f32, from: f32, to: f32, allowed: &[(&str, &str)]) -> Option<(i64, i64, f32)> {
    let m = image::open(mask).ok()?.to_luma8();
    let (gw, gh) = (64u32, 36u32);
    let g0 = image::imageops::resize(&m, gw, gh, image::imageops::FilterType::Triangle);
    // the white outline and shadow round each character count as the character: grown by a cell
    // (about 50 pixels on the card) so the title doesn't sit on them
    let g = image::GrayImage::from_fn(gw, gh, |x, y| {
        let mut v = 0u8;
        for dy in -1i32..=1 {
            for dx in -1i32..=1 {
                let (nx, ny) = (x as i32 + dx, y as i32 + dy);
                if nx >= 0 && ny >= 0 && (nx as u32) < gw && (ny as u32) < gh {
                    v = v.max(g0.get_pixel(nx as u32, ny as u32)[0]);
                }
            }
        }
        image::Luma([v])
    });
    // a face matters far more than a shoulder: the top part of each character (where the head
    // is) counts five times
    let head = |x: u32, y: u32| -> bool {
        let (fx, fy) = ((x as f32 + 0.5) / gw as f32, (y as f32 + 0.5) / gh as f32);
        boxes.iter().any(|&(x0, y0, x1, y1)| {
            let hh = (y1 - y0) * if y1 >= 0.98 { 0.6 } else { 0.35 };
            fx >= x0 && fx <= x1 && fy >= y0 && fy <= y0 + hh
        })
    };
    let weight: Vec<f32> = (0..gh).flat_map(|y| (0..gw).map(move |x| (x, y))).map(|(x, y)| if head(x, y) { 5.0 } else { 1.0 }).collect();
    let cov = |x0: u32, y0: u32, x1: u32, y1: u32| -> f32 {
        let mut t = 0f32;
        let mut n = 0u32;
        for y in y0..y1 {
            for x in x0..x1 {
                t += g.get_pixel(x, y)[0] as f32 / 255.0 * weight[(y * gw + x) as usize];
                n += 1;
            }
        }
        if n == 0 { 1.0 } else { t / n as f32 }
    };
    let (bw, bh) = (((w * gw as f32) as u32).clamp(4, gw - 2), ((h * gh as f32) as u32).clamp(3, gh - 2));
    // keep clear of the card's edges
    let (mx, my) = (2u32, 3u32);
    let mut best: Option<(f32, f32, u32, u32)> = None;
    for y0 in my..=(gh.saturating_sub(bh + my)).max(my) {
        for x0 in mx..=(gw.saturating_sub(bw + mx)).max(mx) {
            let cx = (x0 as f32 + bw as f32 / 2.0) / gw as f32;
            if cx < from || cx > to {
                continue;
            }
            let cy = (y0 as f32 + bh as f32 / 2.0) / gh as f32;
            // only in the places ticked (the 9-box picker), when any are
            if !allowed.is_empty() {
                let col = if cx < 1.0 / 3.0 { "left" } else if cx < 2.0 / 3.0 { "middle" } else { "right" };
                let row = if cy < 1.0 / 3.0 { "top" } else if cy < 2.0 / 3.0 { "middle" } else { "bottom" };
                if !allowed.contains(&(col, row)) {
                    continue;
                }
            }
            let c = cov(x0, y0, x0 + bw, y0 + bh);
            let cost = c + (cy - 0.5).abs() * 0.04;
            if best.map(|b| cost < b.0).unwrap_or(true) {
                best = Some((cost, c, x0, y0));
            }
        }
    }
    let (_, c, x0, y0) = best?;
    let cx = (x0 as f32 + bw as f32 / 2.0) / gw as f32;
    let cy = (y0 as f32 + bh as f32 / 2.0) / gh as f32;
    Some((((cx - 0.5) * 3200.0) as i64, ((cy - 0.5) * 1800.0) as i64, c))
}

/// Where a picture's hand-fixed cut-out is kept, and the marker for "no cut-out" (named after
/// the picture and when it last changed, so a new picture starts afresh)
pub fn hand_paths(picture: &Path) -> Option<(PathBuf, PathBuf)> {
    let meta = std::fs::metadata(picture).ok()?;
    let stamp = meta.modified().ok().and_then(|t| t.duration_since(std::time::UNIX_EPOCH).ok()).map(|d| d.as_secs()).unwrap_or(0);
    let mut hasher = std::collections::hash_map::DefaultHasher::new();
    std::hash::Hash::hash(&picture.to_string_lossy(), &mut hasher);
    let dir = crate::paths::data_dir().join("cutouts");
    let _ = std::fs::create_dir_all(&dir);
    let base = format!("{:016x}-{stamp}-hand", std::hash::Hasher::finish(&hasher));
    Some((dir.join(format!("{base}.png")), dir.join(format!("{base}.none"))))
}

/// The hand-fixed cut-out, if there is one (None also when it's set to no cut-out)
pub fn hand_mask(picture: &Path) -> Option<image::GrayImage> {
    let (mask, _) = hand_paths(picture)?;
    image::open(mask).ok().map(|m| m.to_luma8())
}

/// Whether the picture is set to no cut-out by hand
pub fn hand_none(picture: &Path) -> bool {
    hand_paths(picture).map(|(_, n)| n.exists()).unwrap_or(false)
}

/// Keep a cut-out fixed by hand for this picture
pub fn save_hand(picture: &Path, mask: &image::GrayImage) -> Result<(), String> {
    let (path, none) = hand_paths(picture).ok_or("the picture can't be found")?;
    let _ = std::fs::remove_file(&none);
    mask.save(&path).map_err(|e| e.to_string())?;
    let _ = std::fs::write(path.with_extension("json"), serde_json::to_string(&boxes_of(mask)).unwrap_or_default());
    Ok(())
}

/// Draw this picture's card with no cut-out
pub fn save_hand_none(picture: &Path) {
    if let Some((path, none)) = hand_paths(picture) {
        let _ = std::fs::remove_file(&path);
        let _ = std::fs::remove_file(path.with_extension("json"));
        let _ = std::fs::write(none, "");
    }
}

/// Go back to the cut-out that's found automatically
pub fn clear_hand(picture: &Path) {
    if let Some((path, none)) = hand_paths(picture) {
        let _ = std::fs::remove_file(&path);
        let _ = std::fs::remove_file(path.with_extension("json"));
        let _ = std::fs::remove_file(none);
    }
}

/// The boxes round each character in a mask (shares of the picture); one box round everything
/// when the pieces are too small to count as characters
pub fn boxes_of(mask: &image::GrayImage) -> Vec<(f32, f32, f32, f32)> {
    if let Some((_, b)) = keep_parts(mask, true) {
        return b;
    }
    let (w, h) = mask.dimensions();
    let (mut x0, mut y0, mut x1, mut y1) = (w, h, 0u32, 0u32);
    for (x, y, p) in mask.enumerate_pixels() {
        if p[0] >= 128 {
            x0 = x0.min(x);
            y0 = y0.min(y);
            x1 = x1.max(x);
            y1 = y1.max(y);
        }
    }
    if x1 < x0 {
        return Vec::new();
    }
    vec![(x0 as f32 / w as f32, y0 as f32 / h as f32, (x1 + 1) as f32 / w as f32, (y1 + 1) as f32 / h as f32)]
}

/// How sure the model is, per pixel, that each part of the picture is a character (kept, so
/// it's only worked out once a picture)
pub fn raw_for(picture: &Path, kind: Kind) -> Result<image::GrayImage, String> {
    let meta = std::fs::metadata(picture).map_err(|e| format!("{}: {e}", picture.display()))?;
    let stamp = meta.modified().ok().and_then(|t| t.duration_since(std::time::UNIX_EPOCH).ok()).map(|d| d.as_secs()).unwrap_or(0);
    let mut hasher = std::collections::hash_map::DefaultHasher::new();
    std::hash::Hash::hash(&picture.to_string_lossy(), &mut hasher);
    let dir = crate::paths::data_dir().join("cutouts");
    let _ = std::fs::create_dir_all(&dir);
    let raw_path = dir.join(format!("{:016x}-{stamp}-{}-v2-raw.png", std::hash::Hasher::finish(&hasher), kind.name()));
    if let Ok(r) = image::open(&raw_path) {
        return Ok(r.to_luma8());
    }
    let img = image::open(picture).map_err(|e| format!("{}: {e}", picture.display()))?;
    let r = raw_mask(&img, kind)?;
    let _ = r.save(&raw_path);
    Ok(r)
}

/// Look again just inside a box (x0, y0, x1, y1 in the picture's pixels), zoomed in: for a
/// character too small or faint to be found in the whole picture. Gives the box's cut-out
/// (the box's size); if the model asked for finds nobody, the other one looks.
pub fn look_in_box(img: &image::DynamicImage, kind: Kind, b: (u32, u32, u32, u32)) -> Result<image::GrayImage, String> {
    let (x0, y0, x1, y1) = b;
    let (w, h) = (x1.saturating_sub(x0).max(8), y1.saturating_sub(y0).max(8));
    let crop = img.crop_imm(x0, y0, w, h);
    let m = raw_mask(&crop, kind)?;
    let found = m.pixels().filter(|p| p[0] >= 128).count();
    if found * 50 < (w * h) as usize {
        let o = raw_mask(&crop, kind.other())?;
        if o.pixels().filter(|p| p[0] >= 128).count() > found {
            return Ok(o);
        }
    }
    Ok(m)
}

/// The two masks Sticker Cut draws with, made once next to `mask`:
/// - solid: small holes inside a character filled (the inside of a mug, a gap in the hair), so
///   they aren't left as dark patches of background
/// - outer: every hole filled, so the outline and shadow go round the outside only, never round
///   the inside of a hole
pub fn layers(mask: &Path) -> Option<(PathBuf, PathBuf)> {
    let stem = mask.file_stem()?.to_string_lossy().to_string();
    let solid = mask.with_file_name(format!("{stem}-solid.png"));
    let outer = mask.with_file_name(format!("{stem}-outer.png"));
    let fresh = |p: &Path| -> bool {
        match (std::fs::metadata(p).and_then(|m| m.modified()), std::fs::metadata(mask).and_then(|m| m.modified())) {
            (Ok(a), Ok(b)) => a >= b,
            _ => false,
        }
    };
    if fresh(&solid) && fresh(&outer) {
        return Some((solid, outer));
    }
    let m = image::open(mask).ok()?.to_luma8();
    let (w, h) = m.dimensions();
    let n = (w * h) as usize;
    // background reached from the picture's edges; anything else that's background is a hole
    let mut outside = vec![false; n];
    let mut stack: Vec<(u32, u32)> = Vec::new();
    for x in 0..w {
        stack.push((x, 0));
        stack.push((x, h - 1));
    }
    for y in 0..h {
        stack.push((0, y));
        stack.push((w - 1, y));
    }
    while let Some((x, y)) = stack.pop() {
        let i = (y * w + x) as usize;
        if outside[i] || m.get_pixel(x, y)[0] >= 128 {
            continue;
        }
        outside[i] = true;
        if x > 0 {
            stack.push((x - 1, y));
        }
        if y > 0 {
            stack.push((x, y - 1));
        }
        if x + 1 < w {
            stack.push((x + 1, y));
        }
        if y + 1 < h {
            stack.push((x, y + 1));
        }
    }
    // each hole, and how big it is
    let mut hole = vec![0u32; n];
    let mut sizes = vec![0usize];
    for y in 0..h {
        for x in 0..w {
            let i = (y * w + x) as usize;
            if outside[i] || hole[i] != 0 || m.get_pixel(x, y)[0] >= 128 {
                continue;
            }
            let id = sizes.len() as u32;
            let mut count = 0usize;
            stack.push((x, y));
            while let Some((x, y)) = stack.pop() {
                let j = (y * w + x) as usize;
                if outside[j] || hole[j] != 0 || m.get_pixel(x, y)[0] >= 128 {
                    continue;
                }
                hole[j] = id;
                count += 1;
                if x > 0 {
                    stack.push((x - 1, y));
                }
                if y > 0 {
                    stack.push((x, y - 1));
                }
                if x + 1 < w {
                    stack.push((x + 1, y));
                }
                if y + 1 < h {
                    stack.push((x, y + 1));
                }
            }
            sizes.push(count);
        }
    }
    // holes under 2% of the picture are part of the character; bigger ones (a gap between an
    // arm and the body) stay see-through
    let small = n / 50;
    let solid_img = image::GrayImage::from_fn(w, h, |x, y| {
        let i = (y * w + x) as usize;
        if hole[i] != 0 && sizes[hole[i] as usize] < small { image::Luma([255]) } else { *m.get_pixel(x, y) }
    });
    let outer_img = image::GrayImage::from_fn(w, h, |x, y| {
        let i = (y * w + x) as usize;
        if hole[i] != 0 { image::Luma([255]) } else { *m.get_pixel(x, y) }
    });
    solid_img.save(&solid).ok()?;
    outer_img.save(&outer).ok()?;
    Some((solid, outer))
}
