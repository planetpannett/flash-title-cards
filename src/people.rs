//! Finding people in an episode picture (real or drawn), so Put the title in a clear spot keeps
//! the writing off them. Uses NanoDet-Plus (Apache 2.0, from the OpenCV model zoo), which comes
//! with the app in assets\models, run with tract (no other software needed).
use std::sync::{Mutex, OnceLock};
use tract_onnx::prelude::*;

type Model = std::sync::Arc<TypedRunnableModel>;

const SIZE: usize = 416;
/// how sure it must be that something is a person
const SURE: f32 = 0.3;

fn model() -> Option<&'static Mutex<Model>> {
    static MODEL: OnceLock<Option<Mutex<Model>>> = OnceLock::new();
    MODEL
        .get_or_init(|| {
            let path = crate::paths::assets_dir().join("models").join("person-detector.onnx");
            let load = || -> TractResult<Model> {
                tract_onnx::onnx()
                    .model_for_path(&path)?
                    .with_input_fact(0, f32::fact([1, 3, SIZE, SIZE]).into())?
                    .into_optimized()?
                    .into_runnable()
            };
            match load() {
                Ok(m) => Some(Mutex::new(m)),
                Err(e) => {
                    if std::env::var_os("FTC_DEBUG").is_some() {
                        eprintln!("person finder: {e:?}");
                    }
                    None
                }
            }
        })
        .as_ref()
}

/// A person found: (left, top, right, bottom) as shares of the picture, and how sure
pub type Found = ((f32, f32, f32, f32), f32);

/// The people in a picture
pub fn find(img: &image::DynamicImage) -> Vec<Found> {
    let Some(m) = model() else { return vec![] };
    let small = img.resize_exact(SIZE as u32, SIZE as u32, image::imageops::FilterType::Triangle).to_rgb8();
    // blue, green, red, each with the model's own mean and spread
    let mean = [103.53f32, 116.28, 123.675];
    let std = [57.375f32, 57.12, 58.395];
    let input: Tensor = tract_ndarray::Array4::from_shape_fn((1, 3, SIZE, SIZE), |(_, c, y, x)| {
        let p = small.get_pixel(x as u32, y as u32);
        (p[2 - c] as f32 - mean[c]) / std[c]
    })
    .into();
    let outs = match m.lock().unwrap().run(tvec!(input.into())) {
        Ok(o) => o,
        Err(_) => return vec![],
    };
    // the outputs come in pairs, finest first: class scores (…, 80) and box sides (…, 32)
    let mut found: Vec<Found> = Vec::new();
    let mut levels: Vec<(usize, usize)> = Vec::new(); // (scores output, boxes output)
    for (i, o) in outs.iter().enumerate() {
        let shape = o.shape();
        if shape.len() == 3 && shape[2] == 80 {
            if let Some(j) = outs.iter().position(|b| b.shape().len() == 3 && b.shape()[2] == 32 && b.shape()[1] == shape[1]) {
                levels.push((i, j));
            }
        }
    }
    for (si, bi) in levels {
        let (Ok(scores), Ok(boxes)) = (outs[si].to_plain_array_view::<f32>(), outs[bi].to_plain_array_view::<f32>()) else { continue };
        let n = scores.shape()[1];
        let side = (n as f64).sqrt().round() as usize;
        if side == 0 {
            continue;
        }
        let stride = (SIZE / side) as f32;
        for i in 0..n {
            let sc = scores[[0, i, 0]]; // class 0: person
            if sc < SURE {
                continue;
            }
            let (y, x) = (i / side, i % side);
            let (cx, cy) = (x as f32 * stride + 0.5 * (stride - 1.0), y as f32 * stride + 0.5 * (stride - 1.0));
            let mut d = [0f32; 4];
            for (k, dk) in d.iter_mut().enumerate() {
                let v: Vec<f32> = (0..8).map(|t| boxes[[0, i, k * 8 + t]]).collect();
                let mx = v.iter().cloned().fold(f32::MIN, f32::max);
                let e: Vec<f32> = v.iter().map(|a| (a - mx).exp()).collect();
                let sum: f32 = e.iter().sum();
                *dk = e.iter().enumerate().map(|(t, a)| t as f32 * a / sum).sum::<f32>() * stride;
            }
            let s = SIZE as f32;
            let b = (((cx - d[0]) / s).max(0.0), ((cy - d[1]) / s).max(0.0), ((cx + d[2]) / s).min(1.0), ((cy + d[3]) / s).min(1.0));
            found.push((b, sc));
        }
    }
    // one box per person (the surest of those that overlap)
    found.sort_by(|a, b| b.1.partial_cmp(&a.1).unwrap_or(std::cmp::Ordering::Equal));
    let mut keep: Vec<Found> = Vec::new();
    for f in found {
        let overlaps = keep.iter().any(|k| {
            let ix = (f.0 .2.min(k.0 .2) - f.0 .0.max(k.0 .0)).max(0.0) * (f.0 .3.min(k.0 .3) - f.0 .1.max(k.0 .1)).max(0.0);
            let area = |b: (f32, f32, f32, f32)| (b.2 - b.0) * (b.3 - b.1);
            ix / (area(f.0) + area(k.0) - ix).max(1e-6) > 0.5
        });
        if !overlaps {
            keep.push(f);
        }
    }
    keep
}
