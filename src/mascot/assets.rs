use crate::mascot::animation::Clip;
use crate::mascot::assets_list::{amogus_animation_sheet_bytes, animation_bytes};
use crate::mascot::season::Season;
use crate::models::config::MascotCharacter;
use egui::{ColorImage, Context, TextureHandle, TextureId, TextureOptions};
use image::AnimationDecoder;
use std::collections::HashMap;

/// Union alpha bounding box of a clip in source-canvas coordinates (256x256).
#[derive(Debug, Clone, Copy)]
pub struct BBox {
    pub min_x: f32,
    pub min_y: f32,
    pub max_x: f32,
    pub max_y: f32,
}

/// One decoded GIF for the active season. Frames are stored as premultiplied
/// RGBA in CPU memory (source resolution, never edited) so they can be blended
/// per display frame and composited into a single shared scratch texture.
pub struct LoadedGif {
    pub frames: Vec<Vec<u8>>,
    pub width: usize,
    pub height: usize,
    pub bbox: BBox,
    /// diffs[i] = mean absolute difference between frame i-1 and frame i (diffs[0] = 0).
    pub diffs: Vec<f32>,
    pub used_at: u64,
}

impl LoadedGif {
    pub fn len(&self) -> usize {
        self.frames.len()
    }
}

/// A visual layer to composite for this display frame. Weights of all layers
/// should be positive; they are normalized to 1 before blending, so blending
/// premultiplied colors is mathematically exact and does not wash out alpha.
#[derive(Debug, Clone, Copy)]
pub struct VisualLayer {
    pub season: Season,
    pub clip: Clip,
    pub elapsed_ms: f32,
    pub weight: f32,
}

#[derive(Clone, Copy)]
struct FrameSample {
    key: (Season, &'static str),
    ia: usize,
    ib: usize,
    t: u8,
    w: u16,
}

pub struct AnimationAssets {
    loaded: HashMap<(Season, &'static str), LoadedGif>,
    character: MascotCharacter,
    clock: u64,
    max_cached: usize,
    revision: u64,
    scratch: Option<TextureHandle>,
    scratch_size: (usize, usize),
    out: Vec<u8>,
    last_sig: Option<u64>,
    last_bbox: BBox,
}

impl AnimationAssets {
    pub fn new() -> Self {
        Self {
            loaded: HashMap::new(),
            character: MascotCharacter::MilwyFox,
            clock: 0,
            // A season uses 9 source GIFs; keeping a small LRU avoids unbounded
            // memory while letting two seasons coexist during a cross-fade.
            max_cached: 10,
            revision: 1,
            scratch: None,
            scratch_size: (0, 0),
            out: Vec::new(),
            last_sig: None,
            last_bbox: BBox {
                min_x: 0.0,
                min_y: 0.0,
                max_x: 256.0,
                max_y: 256.0,
            },
        }
    }

    /// Drops every decoded clip of one season (used after a season fade and
    /// when the mascot is disabled).
    pub fn drop_season(&mut self, season: Season) {
        let before = self.loaded.len();
        self.loaded.retain(|(s, _), _| *s != season);
        if self.loaded.len() != before {
            self.revision = self.revision.wrapping_add(1);
            self.last_sig = None;
        }
    }

    pub fn clear(&mut self) {
        self.loaded.clear();
        self.scratch = None;
        self.scratch_size = (0, 0);
        self.out = Vec::new();
        self.last_sig = None;
        self.revision = self.revision.wrapping_add(1);
    }

    pub fn set_character(&mut self, character: MascotCharacter) {
        if self.character != character {
            self.clear();
            self.character = character;
        }
    }

    pub fn loaded_count(&self) -> usize {
        self.loaded.len()
    }

    fn ensure(&mut self, season: Season, gif: &'static str) -> Option<&LoadedGif> {
        self.clock += 1;
        let key = (season, gif);
        if !self.loaded.contains_key(&key) {
            let decoded = decode_gif(self.character, season, gif)?;
            if self.loaded.len() >= self.max_cached {
                if let Some(oldest) = self
                    .loaded
                    .iter()
                    .min_by_key(|(_, a)| a.used_at)
                    .map(|(k, _)| *k)
                {
                    self.loaded.remove(&oldest);
                }
            }
            self.loaded.insert(key, decoded);
            self.revision = self.revision.wrapping_add(1);
            self.last_sig = None;
        }
        let used = self.clock;
        let gif = self.loaded.get_mut(&key)?;
        gif.used_at = used;
        Some(gif)
    }

    /// Blends the requested layers on the CPU into one premultiplied RGBA
    /// texture and returns its id plus the alpha bbox of the top layer (used
    /// for pointer hit-testing). The texture is re-uploaded only when the
    /// sampled frames or weights actually changed.
    pub fn composite(
        &mut self,
        ctx: &Context,
        layers: &[VisualLayer],
    ) -> Option<(TextureId, BBox)> {
        let active: Vec<VisualLayer> = layers
            .iter()
            .copied()
            .filter(|l| l.weight.is_finite() && l.weight > 0.003)
            .collect();
        if active.is_empty() {
            return None;
        }
        let total: f32 = active.iter().map(|l| l.weight).sum();
        if !(total > 0.0) {
            return None;
        }

        let mut samples: Vec<FrameSample> = Vec::with_capacity(active.len());
        let mut top_bbox = None;
        for layer in &active {
            let gif = self.ensure(layer.season, layer.clip.gif())?;
            let (ia, ib, frac) = layer.clip.frame_at(gif, layer.season, layer.elapsed_ms);
            let len = gif.len();
            top_bbox = Some(gif.bbox);
            samples.push(FrameSample {
                key: (layer.season, layer.clip.gif()),
                ia: ia.min(len - 1),
                ib: ib.min(len - 1),
                t: (frac.clamp(0.0, 1.0) * 255.0).round() as u8,
                w: 0,
            });
        }

        // Quantize weights to bytes that sum to exactly 255.
        let mut wsum = 0u16;
        let last_idx = samples.len() - 1;
        for (i, sample) in samples.iter_mut().enumerate() {
            let remaining = 255u16.saturating_sub(wsum);
            let w = if i == last_idx {
                remaining
            } else {
                ((active[i].weight / total).clamp(0.0, 1.0) * 255.0).round() as u16
            }
            .min(remaining);
            sample.w = w;
            wsum += w;
        }

        // Cache key: sampled frames + blend/weight amounts + cache revision.
        let mut sig: u64 =
            1469598103934665603u64 ^ self.revision.wrapping_mul(0x9e37_79b9_7f4a_7c15);
        let mut mix = |v: u64| {
            sig ^= v;
            sig = sig.wrapping_mul(1099511628211);
        };
        for s in &samples {
            mix(season_id(s.key.0));
            for b in s.key.1.bytes() {
                mix(b as u64);
            }
            mix(s.ia as u64);
            mix(s.ib as u64);
            mix(s.t as u64);
            mix(s.w as u64);
        }
        if self.last_sig == Some(sig) {
            if let Some(tex) = &self.scratch {
                let bbox = top_bbox.unwrap_or(self.last_bbox);
                return Some((tex.id(), bbox));
            }
        }

        let (w, h) = {
            let g = self.loaded.get(&samples[0].key)?;
            (g.width, g.height)
        };
        let len = w * h * 4;
        self.out.resize(len, 0);
        self.out.fill(0);
        {
            let loaded = &self.loaded;
            let out = &mut self.out;
            for s in &samples {
                if s.w == 0 {
                    continue;
                }
                let gif = loaded.get(&s.key)?;
                let a = gif.frames.get(s.ia)?;
                let b = gif.frames.get(s.ib)?;
                add_layer(out, a, b, s.t, s.w);
            }
        }

        let image = ColorImage::from_rgba_premultiplied([w, h], &self.out[..len]);
        let need_new = self.scratch.is_none() || self.scratch_size != (w, h);
        if need_new {
            self.scratch =
                Some(ctx.load_texture("mascot:composite", image, TextureOptions::LINEAR));
            self.scratch_size = (w, h);
        } else if let Some(tex) = &mut self.scratch {
            tex.set(image, TextureOptions::LINEAR);
        }
        let bbox = top_bbox?;
        self.last_sig = Some(sig);
        self.last_bbox = bbox;
        Some((self.scratch.as_ref()?.id(), bbox))
    }
}

fn season_id(s: Season) -> u64 {
    match s {
        Season::Winter => 1,
        Season::Spring => 2,
        Season::Summer => 3,
        Season::Autumn => 4,
    }
}

/// Accumulates `weight/255` of the interpolation between frames `a` and `b`
/// into the premultiplied RGBA output buffer.
fn add_layer(out: &mut [u8], a: &[u8], b: &[u8], t: u8, w: u16) {
    let n = out.len().min(a.len()).min(b.len());
    let w32 = w as u32;
    let t32 = t as i32;
    if w32 == 0 || n == 0 {
        return;
    }
    if w32 == 255 && t32 == 0 {
        out[..n].copy_from_slice(&a[..n]);
        return;
    }
    if w32 == 255 && t32 == 255 {
        out[..n].copy_from_slice(&b[..n]);
        return;
    }
    let w_i = w32 as i32;
    for i in 0..n {
        let va = a[i] as i32;
        let vb = b[i] as i32;
        let c = (va + ((vb - va) * t32 + 127) / 255).clamp(0, 255);
        let add = (c * w_i + 127) / 255;
        let v = out[i] as i32 + add;
        out[i] = v.min(255) as u8;
    }
}

fn mean_abs_diff(a: &[u8], b: &[u8]) -> f32 {
    let n = a.len().min(b.len());
    if n == 0 {
        return 0.0;
    }
    let mut sum = 0u64;
    for i in 0..n {
        sum += a[i].abs_diff(b[i]) as u64;
    }
    sum as f32 / n as f32
}

fn decode_gif(character: MascotCharacter, season: Season, gif: &'static str) -> Option<LoadedGif> {
    let decoded: Vec<image::RgbaImage> = if character == MascotCharacter::Amogus {
        let bytes = amogus_animation_sheet_bytes(season, gif)?;
        let sheet = image::load_from_memory(bytes).ok()?.into_rgba8();
        let (w, h) = sheet.dimensions();
        if w != 256 || h == 0 || h % 256 != 0 {
            return None;
        }
        (0..h / 256)
            .map(|row| image::imageops::crop_imm(&sheet, 0, row * 256, 256, 256).to_image())
            .collect()
    } else {
        let bytes = animation_bytes(season, gif)?;
        let decoder = image::codecs::gif::GifDecoder::new(std::io::Cursor::new(bytes)).ok()?;
        decoder
            .into_frames()
            .collect_frames()
            .ok()?
            .into_iter()
            .map(|frame| frame.into_buffer())
            .collect()
    };
    if decoded.is_empty() {
        return None;
    }

    let mut frames: Vec<Vec<u8>> = Vec::with_capacity(decoded.len());
    let mut bbox = BBox {
        min_x: f32::MAX,
        min_y: f32::MAX,
        max_x: f32::MIN,
        max_y: f32::MIN,
    };
    let mut found_pixel = false;
    let mut diffs = Vec::with_capacity(decoded.len());
    let mut raw_size = (0usize, 0usize);

    for buffer in decoded {
        let (w, h) = buffer.dimensions();
        let raw = buffer.as_raw();
        raw_size = (w as usize, h as usize);

        // Premultiply once at decode time; blending then stays linear and
        // alpha-correct for any number of layers.
        let mut pm = vec![0u8; raw.len()];
        for (px, out) in raw.chunks_exact(4).zip(pm.chunks_exact_mut(4)) {
            let a = px[3] as u32;
            out[0] = ((px[0] as u32 * a + 127) / 255) as u8;
            out[1] = ((px[1] as u32 * a + 127) / 255) as u8;
            out[2] = ((px[2] as u32 * a + 127) / 255) as u8;
            out[3] = px[3];
        }

        for y in 0..h {
            for x in 0..w {
                let a = pm[((y * w + x) * 4 + 3) as usize];
                if a > 10 {
                    found_pixel = true;
                    let fx = x as f32;
                    let fy = y as f32;
                    if fx < bbox.min_x {
                        bbox.min_x = fx;
                    }
                    if fy < bbox.min_y {
                        bbox.min_y = fy;
                    }
                    if fx > bbox.max_x {
                        bbox.max_x = fx;
                    }
                    if fy > bbox.max_y {
                        bbox.max_y = fy;
                    }
                }
            }
        }

        let diff = frames
            .last()
            .map(|prev: &Vec<u8>| mean_abs_diff(prev, &pm))
            .unwrap_or(0.0);
        diffs.push(diff);
        frames.push(pm);
    }

    if !found_pixel {
        bbox = BBox {
            min_x: 0.0,
            min_y: 0.0,
            max_x: raw_size.0 as f32,
            max_y: raw_size.1 as f32,
        };
    } else {
        bbox.min_x = bbox.min_x.floor();
        bbox.min_y = bbox.min_y.floor();
        bbox.max_x = (bbox.max_x + 1.0).ceil().min(raw_size.0 as f32);
        bbox.max_y = (bbox.max_y + 1.0).ceil().min(raw_size.1 as f32);
    }
    if diffs.is_empty() {
        diffs.push(0.0);
    }
    diffs[0] = 0.0;
    let _ = season;

    Some(LoadedGif {
        frames,
        width: raw_size.0,
        height: raw_size.1,
        bbox,
        diffs,
        used_at: 0,
    })
}
