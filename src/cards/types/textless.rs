//! Textless – just the image, no text.
use crate::cards::*;
use crate::magick::Magick;

pub struct Textless {
    b: Base,
    env: Env,
}

impl Textless {
    pub fn new(a: &Args, env: &Env) -> Self {
        Textless { b: Base::from(a), env: env.clone() }
    }
}

impl Card for Textless {
    fn create(&self, m: &mut Magick) -> Result<(), String> {
        let src = &self.b.source_file;
        let add_source = if !src.as_os_str().is_empty() && src.exists() {
            cmds![q(src)]
        } else {
            cmds![format!("-size {TITLE_CARD_SIZE}"), "xc:None"]
        };
        let st = Style { blur: self.b.blur, grayscale: self.b.grayscale, blur_profile: "0x60" };
        m.run(&cmds!["convert", add_source, resize_and_style(&st), resize_output(&self.env), q(&self.b.card_file)]);
        Ok(())
    }
}
