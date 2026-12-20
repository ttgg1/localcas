use std::collections::{HashMap, HashSet};
use std::sync::atomic::{AtomicU64, Ordering};
use std::sync::mpsc::{self, Receiver, Sender};
use std::sync::Arc;
use std::thread::JoinHandle;

use super::latex::{rasterize_latex, MathImage, MathStyle};

/// Default maximum number of cached math textures (ready or failed).
pub const MAX_MATH_TEXTURES: usize = 128;

pub(super) type MathKey = (String, MathStyle);

pub(super) struct CacheSlot {
    value: CacheValue,
    last_used: u64,
}

enum CacheValue {
    Ready(egui::TextureHandle),
    Failed,
}

struct RasterJob {
    generation: u64,
    key: MathKey,
    latex: String,
    style: MathStyle,
}

pub(super) struct RasterResult {
    pub(super) generation: u64,
    pub(super) key: MathKey,
    pub(super) result: Result<MathImage, String>,
}

/// State of a formula texture in the asynchronous renderer.
#[derive(Clone)]
pub enum MathTextureState {
    Ready(egui::TextureHandle),
    Pending,
    Failed,
}

/// Async typesetting pipeline: the UI requests `(latex, style)` keys, a
/// worker thread parses/lays out/rasterizes RaTeX off the UI thread, and poll
/// results are uploaded as egui textures on the UI thread. Ready/failed
/// entries are cached in a bounded LRU keyed by `(latex, style)`.
pub struct MathRenderer {
    pub(super) cache: HashMap<MathKey, CacheSlot>,
    tick: u64,
    capacity: usize,
    in_flight: HashSet<MathKey>,
    generation: u64,
    active_generation: Arc<AtomicU64>,
    jobs: Option<Sender<RasterJob>>,
    results: Receiver<RasterResult>,
    worker: Option<JoinHandle<()>>,
}

impl MathRenderer {
    pub fn new(ctx: &egui::Context) -> Self {
        Self::with_capacity(ctx, MAX_MATH_TEXTURES)
    }

    /// Construct a renderer with an explicit LRU capacity (used by tests and
    /// for bounding memory in small environments).
    pub fn with_capacity(ctx: &egui::Context, capacity: usize) -> Self {
        let (job_tx, job_rx) = mpsc::channel::<RasterJob>();
        let (result_tx, result_rx) = mpsc::channel::<RasterResult>();
        let active_generation = Arc::new(AtomicU64::new(0));
        let worker_generation = Arc::clone(&active_generation);
        let repaint_ctx = ctx.clone();
        let worker = std::thread::Builder::new()
            .name("localcas-math-raster".to_string())
            .spawn(move || {
                while let Ok(job) = job_rx.recv() {
                    if job.generation != worker_generation.load(Ordering::Relaxed) {
                        continue;
                    }
                    let result = rasterize_latex(&job.latex, &job.style);
                    if result_tx
                        .send(RasterResult {
                            generation: job.generation,
                            key: job.key,
                            result,
                        })
                        .is_err()
                    {
                        break;
                    }
                    repaint_ctx.request_repaint();
                }
            })
            .expect("failed to spawn math raster worker thread");
        Self {
            cache: HashMap::new(),
            tick: 0,
            capacity: capacity.max(1),
            in_flight: HashSet::new(),
            generation: 0,
            active_generation,
            jobs: Some(job_tx),
            results: result_rx,
            worker: Some(worker),
        }
    }

    /// Invalidate all cached textures and in-flight work when the scheme
    /// changes; results from older generations are discarded.
    pub fn set_generation(&mut self, generation: u64) {
        if generation != self.generation {
            self.generation = generation;
            self.active_generation.store(generation, Ordering::Relaxed);
            self.cache.clear();
            self.in_flight.clear();
        }
    }

    /// Replace the current generation with a fresh one, invalidating caches.
    pub fn clear(&mut self) {
        let next = self.generation.wrapping_add(1);
        self.set_generation(next);
    }

    /// Poll completed worker results, uploading accepted textures onto the UI
    /// thread. Returns `true` when a texture or failure was applied.
    pub fn poll(&mut self, ctx: &egui::Context) -> bool {
        let mut changed = false;
        while let Ok(result) = self.results.try_recv() {
            if result.generation == self.generation {
                self.in_flight.remove(&result.key);
            }
            if self.process_result(ctx, result) {
                changed = true;
            }
        }
        changed
    }

    pub(super) fn process_result(&mut self, ctx: &egui::Context, result: RasterResult) -> bool {
        if result.generation != self.generation {
            return false;
        }
        match result.result {
            Ok(image) => {
                let color_image = egui::ColorImage::from_rgba_unmultiplied(
                    [image.width as usize, image.height as usize],
                    &image.rgba,
                );
                let handle = ctx.load_texture(
                    format!("ratex-math-{}x{}", image.width, image.height),
                    color_image,
                    egui::TextureOptions::LINEAR,
                );
                self.insert(result.key, CacheValue::Ready(handle));
                true
            }
            Err(_) => {
                self.insert(result.key, CacheValue::Failed);
                true
            }
        }
    }

    fn insert(&mut self, key: MathKey, value: CacheValue) {
        self.tick = self.tick.wrapping_add(1);
        let tick = self.tick;
        self.cache.insert(
            key,
            CacheSlot {
                value,
                last_used: tick,
            },
        );
        while self.cache.len() > self.capacity {
            let Some(oldest) = self
                .cache
                .iter()
                .min_by_key(|(_, slot)| slot.last_used)
                .map(|(key, _)| key.clone())
            else {
                break;
            };
            self.cache.remove(&oldest);
        }
    }

    /// Look up a cached texture or enqueue background rasterization.
    ///
    /// Returns [`MathTextureState::Pending`] while the worker is typesetting;
    /// callers should show a subtle placeholder and poll next frame.
    pub fn request(&mut self, latex: &str, style: &MathStyle) -> MathTextureState {
        let key = (latex.to_string(), style.clone());
        self.tick = self.tick.wrapping_add(1);
        let tick = self.tick;
        if let Some(slot) = self.cache.get_mut(&key) {
            slot.last_used = tick;
            return match &slot.value {
                CacheValue::Ready(handle) => MathTextureState::Ready(handle.clone()),
                CacheValue::Failed => MathTextureState::Failed,
            };
        }
        if self.in_flight.contains(&key) {
            return MathTextureState::Pending;
        }
        let job = RasterJob {
            generation: self.generation,
            key: key.clone(),
            latex: latex.to_string(),
            style: style.clone(),
        };
        let sent = self
            .jobs
            .as_ref()
            .is_some_and(|jobs| jobs.send(job).is_ok());
        if sent {
            self.in_flight.insert(key);
            MathTextureState::Pending
        } else {
            MathTextureState::Failed
        }
    }
}

impl Drop for MathRenderer {
    fn drop(&mut self) {
        self.jobs.take();
        if let Some(worker) = self.worker.take() {
            let _ = worker.join();
        }
    }
}

/// Logical display size for a rasterized formula texture.
///
/// RaTeX textures are rendered at `scale_percent` percent of logical pixels
/// (the device pixel ratio), so divide the pixel size by that scale before
/// fitting to `max_width`/`max_height` points.
pub fn display_size(
    pixel_size: egui::Vec2,
    scale_percent: u32,
    max_width: f32,
    max_height: f32,
) -> egui::Vec2 {
    let scale = scale_percent.clamp(1, 1600) as f32 / 100.0;
    let natural = egui::vec2(pixel_size.x / scale, pixel_size.y / scale);
    if natural.x <= 0.0 || natural.y <= 0.0 {
        return natural;
    }
    let max_width = max_width.max(1.0);
    let mut factor = 1.0_f32;
    if natural.x > max_width {
        factor = factor.min(max_width / natural.x);
    }
    if max_height.is_finite() && max_height > 0.0 && natural.y > max_height {
        factor = factor.min(max_height / natural.y);
    }
    natural * factor
}
