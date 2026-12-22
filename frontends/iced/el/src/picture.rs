//! Pictures from files and bytes: decoded in the background, cut and scaled to the place they fill, and kept for as long as
//! a window draws them.

use std::{
    collections::VecDeque,
    hash::{Hash, Hasher},
    path::{Path, PathBuf},
    sync::Arc,
};

use image::imageops::FilterType;
use rustc_hash::{FxHashMap, FxHasher};

use crate::{
    app::{App, AppContext, Entity, WeakEntity},
    geometry::*,
    style::ObjectFit,
};

#[derive(Clone, Copy, PartialEq, Eq, Debug)]
pub enum ImageFormat {
    Png,
}

/// An encoded picture in memory.
#[derive(Debug)]
pub struct Image {
    bytes: Vec<u8>,
    key: u64,
}

impl Image {
    pub fn from_bytes(_: ImageFormat, bytes: Vec<u8>) -> Self {
        let mut h = FxHasher::default();
        bytes.hash(&mut h);
        Image { bytes, key: h.finish() }
    }
}

#[derive(Clone, Debug)]
pub enum ImageSource {
    File(Arc<Path>),
    Data(Arc<Image>),
}

impl From<Arc<Path>> for ImageSource {
    fn from(path: Arc<Path>) -> Self {
        ImageSource::File(path)
    }
}
impl From<PathBuf> for ImageSource {
    fn from(path: PathBuf) -> Self {
        ImageSource::File(path.into())
    }
}
impl From<Arc<Image>> for ImageSource {
    fn from(image: Arc<Image>) -> Self {
        ImageSource::Data(image)
    }
}

impl ImageSource {
    fn key(&self) -> u64 {
        let mut h = FxHasher::default();
        match self {
            ImageSource::File(path) => path.hash(&mut h),
            ImageSource::Data(image) => (1, image.key).hash(&mut h),
        }
        h.finish()
    }

    pub(crate) fn vector(&self) -> Option<&Path> {
        match self {
            ImageSource::File(path) if path.extension().is_some_and(|e| e.eq_ignore_ascii_case("svg")) => {
                Some(path)
            }
            _ => None,
        }
    }

    fn read(&self) -> image::ImageResult<image::DynamicImage> {
        match self {
            ImageSource::File(path) => image::ImageReader::open(path)?.with_guessed_format()?.decode(),
            ImageSource::Data(image) => image::load_from_memory(&image.bytes),
        }
    }
}

/// A picture on its way, or there.
#[derive(Default)]
pub(crate) struct Picture {
    pub shown: Option<iced_core::image::Handle>,
    /// The size it was made for, in pixels.
    made: (u32, u32),
    /// It has no more pixels than these.
    whole: bool,
    /// Its own shape: width to height.
    pub ratio: f32,
    busy: bool,
}

struct Made {
    handle: iced_core::image::Handle,
    whole: bool,
    ratio: f32,
}

const ICON: u32 = 256;

/// The part of the picture that is shown, at no more pixels than its place has. An icon gets all of them: iced's software
/// renderer puts what it has to enlarge a few pixels off.
fn make(source: &ImageSource, fit: ObjectFit, (w, h): (u32, u32)) -> image::ImageResult<Made> {
    let mut picture = source.read()?;
    let (pw, ph) = (picture.width().max(1), picture.height().max(1));
    let ratio = pw as f32 / ph as f32;
    if fit == ObjectFit::Cover {
        let place = w as f32 / h as f32;
        let (cw, ch) = if ratio > place {
            (((ph as f32 * place).round() as u32).clamp(1, pw), ph)
        } else {
            (pw, ((pw as f32 / place).round() as u32).clamp(1, ph))
        };
        picture = picture.crop_imm((pw - cw) / 2, (ph - ch) / 2, cw, ch);
    }
    let (pw, ph) = (picture.width(), picture.height());
    let share = (w as f32 / pw as f32).max(h as f32 / ph as f32);
    let whole = share >= 1.0;
    if !whole || share > 1.0 && w.max(h) <= ICON {
        let to = |v: u32| ((v as f32 * share).round() as u32).max(1);
        picture = picture.resize_exact(to(pw), to(ph), FilterType::Triangle);
    }
    let pixels = picture.into_rgba8();
    let (w, h) = pixels.dimensions();
    Ok(Made { handle: iced_core::image::Handle::from_rgba(w, h, pixels.into_raw()), whole, ratio })
}

#[derive(Default)]
pub(crate) struct Pictures {
    known: FxHashMap<(u64, i32), WeakEntity<Picture>>,
    /// The last ones asked for stay a little longer: what scrolls out comes back.
    recent: VecDeque<Entity<Picture>>,
}

const RECENT: usize = 32;

impl App {
    /// The picture for a place. The window that asks is drawn again when it has come.
    pub(crate) fn picture(&mut self, source: &ImageSource, fit: ObjectFit, place: Size) -> Entity<Picture> {
        let scale = self.scale();
        let to = |v: Pixels| ((v.0 * scale).ceil() as u32).clamp(1, 4096);
        let size = (to(place.width), to(place.height));
        // (a covering picture is cut to its place's shape)
        let shape = if fit == ObjectFit::Cover { (size.0 as f32 / size.1 as f32 * 50.0).round() as i32 } else { 0 };
        let key = (source.key(), shape);
        let known = self.pictures.known.get(&key).and_then(WeakEntity::upgrade);
        let entity = known.unwrap_or_else(|| {
            let entity = self.new(|_| Picture::default());
            self.pictures.known.retain(|_, p| p.upgrade().is_some());
            self.pictures.known.insert(key, entity.downgrade());
            self.pictures.recent.push_back(entity.clone());
            if self.pictures.recent.len() > RECENT {
                self.pictures.recent.pop_front();
            }
            entity
        });
        let p = entity.read(self);
        let small = !p.whole && (size.0 as f32 > p.made.0 as f32 * 1.25 || size.1 as f32 > p.made.1 as f32 * 1.25);
        if !p.busy && small {
            entity.update(self, |p, _| p.busy = true);
            let source = source.clone();
            let made = self.background_spawn(async move {
                make(&source, fit, size).map_err(|error| log::debug!("a picture, {source:?}: {error}")).ok()
            });
            let to = entity.downgrade();
            self.spawn(async move |cx| {
                let made = made.await;
                let _ = to.update(cx, |p, cx| {
                    p.busy = false;
                    p.made = size;
                    match made {
                        Some(made) => (p.shown, p.whole, p.ratio) = (Some(made.handle), made.whole, made.ratio),
                        // (one that cannot be read is not tried again at each frame)
                        None => p.whole = true,
                    }
                    cx.notify();
                });
            })
            .detach();
        }
        entity
    }
}
