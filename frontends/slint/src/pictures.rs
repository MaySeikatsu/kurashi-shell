//! Pictures as pixels of the size they are shown at: icons from the icon font, applications' icons, covers and photos. Slint's
//! software renderer draws a picture of the right size as it is and scales any other without smoothing, so none reaches it
//! unscaled. Files are read on a thread beside the shell's, which ends when nothing is left to read.

use std::{
    cell::RefCell,
    collections::HashMap,
    path::Path,
    sync::{Arc, Mutex},
};

use slint::{Rgba8Pixel, SharedPixelBuffer};
use tiny_skia::Pixmap;

use crate::{
    app,
    el::ObjectFit,
    icons,
    paper::{self, Inks},
};

type Pixels = SharedPixelBuffer<Rgba8Pixel>;

#[derive(Debug, Clone, PartialEq, Eq, Hash)]
pub enum Source {
    File(Arc<Path>),
    /// A picture that came inside a document, by the hash of its bytes.
    Bytes(u64, Arc<[u8]>),
    /// A name of the icon font: family, name, filled, weight. Only its shape: the colour comes later.
    Icon(Arc<str>, Arc<str>, bool, u32),
}

#[derive(Debug, Clone, PartialEq, Eq, Hash)]
struct Key {
    source: Source,
    w: u32,
    h: u32,
    cover: bool,
    radius: u32,
}

enum Kept {
    Coming,
    None,
    Here(Pixels),
}

#[derive(Default)]
struct Store {
    kept: HashMap<Key, (Kept, u64)>,
    turn: u64,
    bytes: usize,
}

/// What is kept of pictures that are not on screen now.
const ROOM: usize = 24 << 20;
/// A picture larger than this is not read while a frame waits.
const SLOW: usize = 8 << 10;

/// What is to be read, and whether a thread does.
static QUEUE: Mutex<(Vec<Key>, bool)> = Mutex::new((Vec::new(), false));

thread_local!(static STORE: RefCell<Store> = RefCell::default());

/// The inks photographs are printed in, while the showcase is on.
static INKS: Mutex<Option<Inks>> = Mutex::new(None);
/// A picture smaller than this is a sign, and stays one.
const PHOTO: u32 = 64;

pub fn printed(inks: Inks) {
    let mut known = INKS.lock().unwrap();
    if known.as_ref() != Some(&inks) {
        *known = Some(inks);
        STORE.with_borrow_mut(|s| tidy_in(s, 0));
    }
}

pub fn image(map: Pixmap) -> slint::Image {
    let (w, h) = (map.width(), map.height());
    let mut out = SharedPixelBuffer::<Rgba8Pixel>::new(w, h);
    out.make_mut_bytes().copy_from_slice(map.data());
    slint::Image::from_rgba8_premultiplied(out)
}

/// The picture, `w` × `h` pixels large; None while it is read, or where it cannot be.
pub fn get(source: &Source, w: u32, h: u32, fit: ObjectFit, radius: f32) -> Option<slint::Image> {
    pixels(source, w, h, fit, radius).map(slint::Image::from_rgba8_premultiplied)
}

pub fn pixels(source: &Source, w: u32, h: u32, fit: ObjectFit, radius: f32) -> Option<Pixels> {
    if w == 0 || h == 0 {
        return None;
    }
    let key = Key {
        source: source.clone(),
        w: w.min(8192),
        h: h.min(8192),
        cover: fit == ObjectFit::Cover,
        radius: radius.round() as u32,
    };
    let known = STORE.with_borrow_mut(|s| {
        s.turn += 1;
        let turn = s.turn;
        let (kept, used) = s.kept.get_mut(&key)?;
        *used = turn;
        Some(match kept {
            Kept::Here(p) => Some(p.clone()),
            _ => None,
        })
    });
    if let Some(known) = known {
        return known;
    }
    let slow = match source {
        Source::File(_) => true,
        Source::Bytes(_, bytes) => bytes.len() > SLOW,
        _ => false,
    };
    if !slow {
        let made = make(&key);
        put(key, made.clone());
        return made;
    }
    STORE.with_borrow_mut(|s| {
        let turn = s.turn;
        s.kept.insert(key.clone(), (Kept::Coming, turn));
    });
    let mut queue = QUEUE.lock().unwrap();
    queue.0.push(key);
    if !std::mem::replace(&mut queue.1, true) {
        let call = crate::platform::caller();
        std::thread::spawn(move || {
            loop {
                let key = {
                    let mut queue = QUEUE.lock().unwrap();
                    // (the last asked for is what is seen now)
                    let Some(key) = queue.0.pop() else {
                        queue.1 = false;
                        return;
                    };
                    key
                };
                let made = make(&key).map(|p| p.as_bytes().to_vec());
                call(Box::new(move || {
                    let (w, h) = (key.w, key.h);
                    put(key, made.map(|b| SharedPixelBuffer::clone_from_slice(&b, w, h)));
                    app::refresh_all();
                }));
            }
        });
    }
    None
}

fn put(key: Key, made: Option<Pixels>) {
    STORE.with_borrow_mut(|s| {
        let turn = s.turn;
        s.bytes += made.as_ref().map_or(0, |p| p.as_bytes().len());
        s.kept.insert(key, (made.map_or(Kept::None, Kept::Here), turn));
        if s.bytes > ROOM {
            tidy_in(s, ROOM / 2);
        }
    });
}

fn tidy_in(s: &mut Store, to: usize) {
    let mut order: Vec<(u64, Key)> = s.kept.iter().map(|(k, (_, used))| (*used, k.clone())).collect();
    order.sort_by_key(|o| o.0);
    for (_, key) in order {
        if s.bytes <= to {
            break;
        }
        if let Some((Kept::Here(p), _)) = s.kept.remove(&key) {
            s.bytes -= p.as_bytes().len();
        }
    }
}

/// Forgets what is not needed at rest. (What is on screen is held by the element that shows it.)
pub fn tidy() {
    STORE.with_borrow_mut(|s| tidy_in(s, 2 << 20));
}

fn make(key: &Key) -> Option<Pixels> {
    let mut map = match &key.source {
        Source::Icon(family, name, fill, weight) => icons::draw(family, name, *fill, *weight, key.w)?,
        Source::File(path) if path.extension().is_some_and(|e| e == "svg" || e == "svgz") => {
            svg(&std::fs::read(path).ok()?, key)?
        }
        Source::File(path) => raster(&std::fs::read(path).ok()?, key)?,
        Source::Bytes(_, bytes) => raster(bytes, key).or_else(|| svg(bytes, key))?,
    };
    if key.radius > 0 {
        let mut mask = tiny_skia::Mask::new(key.w, key.h)?;
        let mut shape = tiny_skia::PathBuilder::new();
        let (w, h) = (key.w as f32, key.h as f32);
        let r = (key.radius as f32).min(w.min(h) / 2.0);
        let k = r * 0.447_715_2;
        shape.move_to(r, 0.0);
        shape.line_to(w - r, 0.0);
        shape.cubic_to(w - k, 0.0, w, k, w, r);
        shape.line_to(w, h - r);
        shape.cubic_to(w, h - k, w - k, h, w - r, h);
        shape.line_to(r, h);
        shape.cubic_to(k, h, 0.0, h - k, 0.0, h - r);
        shape.line_to(0.0, r);
        shape.cubic_to(0.0, k, k, 0.0, r, 0.0);
        shape.close();
        mask.fill_path(&shape.finish()?, tiny_skia::FillRule::Winding, true, tiny_skia::Transform::identity());
        map.apply_mask(&mask);
    }
    let mut out = Pixels::new(map.width(), map.height());
    out.make_mut_bytes().copy_from_slice(map.data());
    if !matches!(key.source, Source::Icon(..))
        && key.w.min(key.h) >= PHOTO
        && let Some(inks) = &*INKS.lock().unwrap()
    {
        paper::photograph(out.make_mut_slice(), key.w as usize, inks);
    }
    Some(out)
}

fn raster(bytes: &[u8], key: &Key) -> Option<Pixmap> {
    let reader = image::ImageReader::new(std::io::Cursor::new(bytes)).with_guessed_format().ok()?;
    fitted(reader.decode().ok()?.into_rgba8(), key)
}

fn fitted(pic: image::RgbaImage, key: &Key) -> Option<Pixmap> {
    let (w, h) = (pic.width() as f32, pic.height() as f32);
    let (tw, th) = (key.w as f32, key.h as f32);
    let by = if key.cover { (tw / w).max(th / h) } else { (tw / w).min(th / h) };
    let (nw, nh) = (((w * by).round() as u32).max(1), ((h * by).round() as u32).max(1));
    let pic = if (nw, nh) == (pic.width(), pic.height()) {
        pic
    } else {
        // (averaging first makes a large photo small quickly; the last step is the good one)
        let pic = if by < 0.25 { image::imageops::thumbnail(&pic, nw * 2, nh * 2) } else { pic };
        image::imageops::resize(&pic, nw, nh, image::imageops::FilterType::Triangle)
    };
    let mut map = Pixmap::new(key.w, key.h)?;
    let (ox, oy) = ((nw as i32 - key.w as i32) / 2, (nh as i32 - key.h as i32) / 2);
    let out = map.pixels_mut();
    for y in 0..key.h as i32 {
        for x in 0..key.w as i32 {
            let (sx, sy) = (x + ox, y + oy);
            if sx >= 0 && sy >= 0 && sx < nw as i32 && sy < nh as i32 {
                let [r, g, b, a] = pic.get_pixel(sx as u32, sy as u32).0;
                out[(y as u32 * key.w + x as u32) as usize] =
                    tiny_skia::ColorU8::from_rgba(r, g, b, a).premultiply();
            }
        }
    }
    Some(map)
}

fn svg(bytes: &[u8], key: &Key) -> Option<Pixmap> {
    let tree = resvg::usvg::Tree::from_data(bytes, &Default::default()).ok()?;
    let (w, h) = (tree.size().width(), tree.size().height());
    let by = (key.w as f32 / w).min(key.h as f32 / h);
    let mut map = resvg::tiny_skia::Pixmap::new(key.w, key.h)?;
    let at = resvg::tiny_skia::Transform::from_scale(by, by)
        .post_translate((key.w as f32 - w * by) / 2.0, (key.h as f32 - h * by) / 2.0);
    resvg::render(&tree, at, &mut map.as_mut());
    Pixmap::from_vec(map.take(), tiny_skia::IntSize::from_wh(key.w, key.h)?)
}
