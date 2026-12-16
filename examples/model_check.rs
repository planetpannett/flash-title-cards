//! model_check MODEL.onnx SIZE: loads a model with tract and runs it once on grey
use tract_onnx::prelude::*;
fn main() {
    let a: Vec<String> = std::env::args().collect();
    let size: usize = a[2].parse().unwrap();
    let t = std::time::Instant::now();
    let m = tract_onnx::onnx().model_for_path(&a[1]).and_then(|m| m.with_input_fact(0, f32::fact([1, 3, size, size]).into())).and_then(|m| m.into_optimized()).and_then(|m| m.into_runnable());
    match m {
        Ok(m) => {
            println!("loaded in {:.1}s", t.elapsed().as_secs_f32());
            let input: Tensor = tract_ndarray::Array4::<f32>::from_elem((1, 3, size, size), 0.1).into();
            let t = std::time::Instant::now();
            match m.run(tvec!(input.into())) {
                Ok(o) => println!("ran in {:.1}s, {} outputs, first {:?}", t.elapsed().as_secs_f32(), o.len(), o[0].shape()),
                Err(e) => println!("run failed: {e:?}"),
            }
        }
        Err(e) => println!("load failed: {e:?}"),
    }
}
