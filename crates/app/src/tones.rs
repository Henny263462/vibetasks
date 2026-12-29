use gpui::Rgba;

pub const ACCENTS: &[(&str, &str)] = &[
    ("#d9501c", "Orange"),
    ("#d92d3a", "Red"),
    ("#d6409f", "Pink"),
    ("#8b5cf6", "Violet"),
    ("#5161e8", "Indigo"),
    ("#2f7de1", "Blue"),
    ("#0f8fa3", "Turquoise"),
    ("#2b8a57", "Green"),
    ("#e0a01a", "Yellow"),
    ("#66727d", "Gray"),
];

pub struct Shade {
    pub name: &'static str,
    shift: [f32; 3],
    depth: f32,
}

pub const TONES: &[Shade] = &[
    Shade { name: "Slate", shift: [0., 0., 0.], depth: 1. },
    Shade { name: "Sand", shift: [0.026, 0.008, -0.022], depth: 1. },
    Shade { name: "Night", shift: [-0.026, -0.004, 0.05], depth: 1. },
    Shade { name: "Forest", shift: [-0.02, 0.018, -0.008], depth: 1. },
    Shade { name: "Plum", shift: [0.018, -0.016, 0.034], depth: 1. },
    Shade { name: "Contrast", shift: [0., 0., 0.], depth: 0. },
];

pub fn tone_of(name: &str) -> &'static Shade {
    TONES.iter().find(|shade| shade.name == name).unwrap_or(&TONES[0])
}

impl Shade {
    pub fn apply(&self, color: Rgba, dark: bool) -> Rgba {
        if self.depth == 0. {
            let bend = |part: f32| if dark { (part - 0.12).max(0.) * 1.15 } else { (part + 0.045).min(1.) };
            return Rgba { r: bend(color.r), g: bend(color.g), b: bend(color.b), a: color.a };
        }
        let [red, green, blue] = self.shift.map(|part| if dark { part } else { part * 0.8 });
        let add = |part: f32, by: f32| (part * self.depth + by).clamp(0., 1.);
        Rgba { r: add(color.r, red), g: add(color.g, green), b: add(color.b, blue), a: color.a }
    }
}

pub fn light(color: Rgba) -> f32 {
    let part = |value: f32| if value <= 0.04045 { value / 12.92 } else { ((value + 0.055) / 1.055).powf(2.4) };
    0.2126 * part(color.r) + 0.7152 * part(color.g) + 0.0722 * part(color.b)
}

fn contrast(one: Rgba, two: Rgba) -> f32 {
    let (one, two) = (light(one), light(two));
    (one.max(two) + 0.05) / (one.min(two) + 0.05)
}

fn mix(from: Rgba, to: f32, share: f32) -> Rgba {
    let part = |value: f32| value + (to - value) * share;
    Rgba { r: part(from.r), g: part(from.g), b: part(from.b), a: from.a }
}

pub fn accent_of(main: Rgba, dark: bool, panel: Rgba) -> (Rgba, Rgba) {
    let end = if dark { 1. } else { 0. };
    let steps = (0..=20).map(|step| mix(main, end, step as f32 * 0.04));
    let accent = steps.clone().find(|color| contrast(*color, panel) >= 5.).unwrap_or(mix(main, end, 0.8));
    (accent, mix(main, end, 0.12))
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn accents_stay_readable() {
        for (color, name) in ACCENTS {
            let main = Rgba::try_from(*color).expect("color");
            for (dark, panel) in [(true, gpui::rgb(0x1f2124)), (false, gpui::rgb(0xfcfcfc))] {
                assert!(contrast(accent_of(main, dark, panel).0, panel) >= 5., "{name} {dark}");
            }
            assert!(vibetasks_lang::known(name));
        }
        assert!(TONES.iter().all(|tone| vibetasks_lang::known(tone.name)));
    }
}
