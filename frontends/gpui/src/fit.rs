//! One allocation for a whole bar (docs/ux/bar-fit.md of the main shell): the middle stays in the middle while the ends
//! leave it room, then gives way by the least amount; what has no room leaves the bar from the crowded side's inner end,
//! the ends' anchors last, into a key with the count that opens a card with them.

use std::{
    cell::{Cell, RefCell},
    rc::Rc,
};

use gpui::{
    AnyElement, App, AvailableSpace, Bounds, Context, Element, ElementId, GlobalElementId, Hsla,
    InspectorElementId, InteractiveElement, IntoElement, LayoutId, MouseButton, ParentElement, Pixels, Point,
    Render, Role as A11y, SharedString, StatefulInteractiveElement, Style, Styled, Window, div, fill,
    layer_shell::{Anchor, KeyboardInteractivity, Layer},
    point,
    prelude::FluentBuilder,
    px, relative, size,
};
use kurashi_client::{Edge, Look as _, Role, layout::Module};

use crate::{
    decor,
    icons::icon,
    kit, local,
    modules::{self, Form, Place},
    store::{self, Base},
    ui::Ui,
    windows::{self, Output, Spec},
};

/// The key's length along the bar: reserved before it is known whether it is needed.
const KEY: f32 = 44.0;

/// Those the hand finds blind stay longest, the island always.
fn rank(id: &str) -> u8 {
    match id {
        "island" => 2,
        "launcher" | "workspaces" | "quick" | "clock" => 1,
        _ if id.starts_with("sidebar_") => 1,
        _ => 0,
    }
}

/// How a module stands on the bar.
#[derive(Clone, Copy, PartialEq, Eq, Debug)]
enum Stand {
    Full,
    Short,
    Gone,
}

/// What a module takes of the bar's length.
#[derive(Clone, Copy)]
struct Need {
    full: f32,
    short: Option<f32>,
    rank: u8,
    elastic: bool,
}

/// How the modules stand, and where the middle starts. `zones` are what start, middle and end need. The short forms come
/// first, those of any length before the others; then modules leave.
fn allot(zones: &[Vec<Need>; 3], all: f32, gap: f32) -> ([Vec<Stand>; 3], f32) {
    type On = [Vec<Stand>; 3];
    let mut on: On = [0, 1, 2].map(|z| vec![Stand::Full; zones[z].len()]);
    let len = |z: usize, on: &On| {
        let (mut sum, mut n) = (0.0, 0);
        for (need, stand) in zones[z].iter().zip(&on[z]) {
            let w = match stand {
                Stand::Full => need.full,
                Stand::Short => need.short.unwrap_or(need.full),
                Stand::Gone => 0.0,
            };
            if w > 0.0 {
                sum += w;
                n += 1;
            }
        }
        if on[z].contains(&Stand::Gone) {
            sum += KEY;
            n += 1;
        }
        sum + gap * (n as f32 - 1.0).max(0.0)
    };
    // (a zone's distance to the next)
    let apart =
        |on: &On| gap * 3.0 * ([0, 1, 2].iter().filter(|z| len(**z, on) > 0.0).count() as f32 - 1.0).max(0.0);
    let over = |on: &On| (0..3).map(|z| len(z, on)).sum::<f32>() + apart(on) > all;
    // The next to give way: at the crowded side's inner end, which is the start's last and the end's first.
    let next = |on: &On, can: &dyn Fn(usize, usize) -> bool| {
        let s = (0..zones[0].len()).rfind(|i| can(0, *i));
        let e = (0..zones[2].len()).find(|i| can(2, *i));
        match (s, e) {
            (Some(s), Some(_)) if len(0, on) >= len(2, on) => Some((0, s)),
            (_, Some(e)) => Some((2, e)),
            (Some(s), None) => Some((0, s)),
            (None, None) => None,
        }
    };
    for elastic in [true, false] {
        while over(&on) {
            let can = |z: usize, i: usize| {
                let need = zones[z][i];
                on[z][i] == Stand::Full && need.elastic == elastic && need.short.is_some_and(|s| s < need.full)
            };
            let Some((z, i)) = next(&on, &can).or((0..zones[1].len()).find(|i| can(1, *i)).map(|i| (1, i))) else {
                break;
            };
            on[z][i] = Stand::Short;
        }
    }
    for top in 0..2 {
        while over(&on) {
            let can =
                |z: usize, i: usize| on[z][i] != Stand::Gone && zones[z][i].rank <= top && zones[z][i].full > 0.0;
            let Some((z, i)) = next(&on, &can) else { break };
            on[z][i] = Stand::Gone;
        }
    }
    let (s, c, e) = (len(0, &on), len(1, &on), len(2, &on));
    let (low, high) =
        (if s > 0.0 { s + gap * 3.0 } else { 0.0 }, all - c - if e > 0.0 { e + gap * 3.0 } else { 0.0 });
    let middle = ((all - c) / 2.0).min(high).max(low);
    (on, middle)
}

/// What a zone without a bar stands on.
#[derive(Clone, Copy)]
pub struct Block {
    pub ground: Hsla,
    pub radius: f32,
    pub pad: f32,
}

type More = Box<dyn Fn(usize, usize) -> AnyElement>;

/// A module as it is given to the bar.
pub struct Item {
    pub id: SharedString,
    pub full: AnyElement,
    /// Its short form, given only to a bar that is crowded.
    pub short: Option<AnyElement>,
    pub elastic: bool,
}

/// The three zones of a bar, along its length.
pub struct Fit {
    pub side: bool,
    pub gap: f32,
    pub zones: [Vec<Item>; 3],
    pub block: Option<Block>,
    /// The key for a zone and how many of its modules gave way.
    pub more: More,
    /// Told which modules did, by zone.
    pub gone: Rc<RefCell<[Vec<usize>; 3]>>,
    /// Told whether they do not all fit in full: the next frame then brings the short forms.
    pub crowded: Rc<Cell<bool>>,
}

#[derive(Default)]
pub struct Placed {
    shown: Vec<AnyElement>,
    blocks: Vec<Bounds<Pixels>>,
}

impl Element for Fit {
    type RequestLayoutState = ();
    type PrepaintState = Placed;

    fn id(&self) -> Option<ElementId> {
        None
    }

    fn source_location(&self) -> Option<&'static std::panic::Location<'static>> {
        None
    }

    fn request_layout(
        &mut self,
        _: Option<&GlobalElementId>,
        _: Option<&InspectorElementId>,
        window: &mut Window,
        cx: &mut App,
    ) -> (LayoutId, ()) {
        let mut style = Style::default();
        style.size.width = relative(1.0).into();
        style.size.height = relative(1.0).into();
        (window.request_layout(style, [], cx), ())
    }

    fn prepaint(
        &mut self,
        _: Option<&GlobalElementId>,
        _: Option<&InspectorElementId>,
        bounds: Bounds<Pixels>,
        _: &mut (),
        window: &mut Window,
        cx: &mut App,
    ) -> Placed {
        let side = self.side;
        let along = |s: gpui::Size<Pixels>| f32::from(if side { s.height } else { s.width });
        let room = size(AvailableSpace::MaxContent, AvailableSpace::MaxContent);
        // Full and short.
        type Sizes = (gpui::Size<Pixels>, Option<gpui::Size<Pixels>>);
        let mut sizes: [Vec<Sizes>; 3] = Default::default();
        for (z, zone) in self.zones.iter_mut().enumerate() {
            let mut measure = |item: &mut Item| {
                let full = item.full.layout_as_root(room, window, cx);
                (full, item.short.as_mut().map(|el| el.layout_as_root(room, window, cx)))
            };
            sizes[z] = zone.iter_mut().map(&mut measure).collect();
        }
        let needs: [Vec<Need>; 3] = [0, 1, 2].map(|z| {
            let need = |(item, (full, short)): (&Item, &Sizes)| Need {
                full: along(*full),
                short: short.map(along),
                rank: rank(&item.id),
                elastic: item.elastic,
            };
            self.zones[z].iter().zip(&sizes[z]).map(need).collect()
        });
        let pad = self.block.map_or(0.0, |b| b.pad);
        let all = along(bounds.size) - 6.0 * pad;
        let (on, middle) = allot(&needs, all, self.gap);
        *self.gone.borrow_mut() =
            [0, 1, 2].map(|z| (0..on[z].len()).filter(|i| on[z][*i] == Stand::Gone).collect());
        self.crowded.set(on.iter().flatten().any(|s| *s != Stand::Full));
        let mut out = Placed::default();
        for (z, zone) in std::mem::take(&mut self.zones).into_iter().enumerate() {
            let mut line: Vec<(AnyElement, gpui::Size<Pixels>)> = zone
                .into_iter()
                .zip(&sizes[z])
                .zip(&on[z])
                .filter_map(|((item, (full, short)), stand)| match stand {
                    Stand::Full => Some((item.full, *full)),
                    Stand::Short => item.short.zip(*short),
                    Stand::Gone => None,
                })
                .filter(|(_, s)| along(*s) > 0.0)
                .collect();
            let gone = on[z].iter().filter(|s| **s == Stand::Gone).count();
            if gone > 0 {
                let mut key = (self.more)(z, gone);
                let s = key.layout_as_root(room, window, cx);
                line.insert(if z == 0 { line.len() } else { 0 }, (key, s));
            }
            if line.is_empty() {
                continue;
            }
            let long = line.iter().map(|(_, s)| along(*s)).sum::<f32>() + self.gap * (line.len() as f32 - 1.0);
            let start = match z {
                0 => pad,
                1 => middle + 3.0 * pad,
                _ => along(bounds.size) - pad - long,
            };
            let place = |at: f32, across: Pixels| {
                if side {
                    bounds.origin + point((bounds.size.width - across) / 2.0, px(at))
                } else {
                    bounds.origin + point(px(at), (bounds.size.height - across) / 2.0)
                }
            };
            if self.block.is_some() {
                let (o, l) = (
                    place(start - pad, if side { bounds.size.width } else { bounds.size.height }),
                    px(long + 2.0 * pad),
                );
                let s = if side { size(bounds.size.width, l) } else { size(l, bounds.size.height) };
                out.blocks.push(Bounds::new(o, s));
            }
            let mut at = start;
            for (mut el, s) in line {
                // (whole pixels: a glyph between two is blurred)
                el.prepaint_at(place(at.round(), if side { s.width } else { s.height }), window, cx);
                at += along(s) + self.gap;
                out.shown.push(el);
            }
        }
        out
    }

    fn paint(
        &mut self,
        _: Option<&GlobalElementId>,
        _: Option<&InspectorElementId>,
        _: Bounds<Pixels>,
        _: &mut (),
        placed: &mut Placed,
        window: &mut Window,
        cx: &mut App,
    ) {
        if let Some(block) = self.block {
            for bounds in &placed.blocks {
                window.paint_quad(fill(*bounds, block.ground).corner_radii(px(block.radius)));
            }
        }
        for el in &mut placed.shown {
            el.paint(window, cx);
        }
    }
}

/// The card with the modules a bar had no room for.
#[derive(Debug, Clone, PartialEq)]
pub struct Over {
    pub output: SharedString,
    pub edge: Edge,
    pub zone: usize,
    pub thick: f32,
    /// The key it opened from, in the output's coordinates.
    pub rect: Bounds<Pixels>,
}

/// The key: three dots and the count.
pub fn key(over: Over, n: usize, name: SharedString, at: Place, l: &crate::look::Look) -> AnyElement {
    let rect = Rc::new(Cell::new(Bounds::default()));
    let here = rect.clone();
    let id = SharedString::from(format!("more-{}", over.zone));
    kit::press(id, l.high.opacity(0.0), l.high, l.highest, l)
        .role(A11y::Button)
        .aria_label(name)
        .relative()
        .flex_none()
        .items_center()
        .justify_center()
        .map(|el| {
            if at.edge.is_side() {
                el.h(px(KEY)).w(px(at.thick - 6.0)).flex_col()
            } else {
                el.w(px(KEY)).h(px(at.thick - 6.0))
            }
        })
        .rounded(px(l.r_sm))
        .gap(px(l.xs))
        .child(icon("more_horiz", l.icon, l.c("bar.fg", l.fg), false, l))
        .child(kit::text(n.to_string(), l.caption, l.dim).font_weight(l.bold()))
        .child(crate::ui::placed(rect))
        .on_click(move |_, _, cx| {
            let mut over = over.clone();
            over.rect = Bounds::new(here.get().origin + at.origin, here.get().size);
            crate::peek::hide(cx);
            let same = local::of(cx)
                .crowd
                .as_ref()
                .is_some_and(|o| (&o.output, o.edge, o.zone) == (&over.output, over.edge, over.zone));
            show((!same).then_some(over), cx);
        })
        .into_any_element()
}

pub fn show(over: Option<Over>, cx: &mut App) {
    if local::of(cx).crowd != over {
        local::change(cx, |l| l.crowd = over);
        windows::reconcile(cx);
    }
}

pub fn spec(output: &Output, cx: &mut App) -> Option<Spec> {
    let over = local::of(cx).crowd.clone().filter(|o| o.output == output.name)?;
    // A card that a module opens takes the screen: this one goes. So does it when the bar has room again.
    let ui = store::doc("runtime.ui", cx);
    if !ui.text("panel").is_empty() || ui.on("popup") || !ui.text("tray").is_empty() || crowd(&over, cx).is_empty()
    {
        cx.defer(|cx| show(None, cx));
        return None;
    }
    Some(Spec {
        layer: Layer::Overlay,
        anchor: Anchor::TOP | Anchor::BOTTOM | Anchor::LEFT | Anchor::RIGHT,
        width: 0.0,
        height: 0.0,
        margin: [0.0; 4],
        zone: -1.0,
        keys: KeyboardInteractivity::Exclusive,
    })
}

fn crowd(over: &Over, cx: &mut App) -> Vec<Module> {
    let layout = store::layout(cx).of(&over.output);
    let Some(bar) = crate::bar::stands(over.edge, &layout) else { return Vec::new() };
    let zone = [&bar.zones.start, &bar.zones.center, &bar.zones.end][over.zone];
    let gone = local::of(cx).gone.get(&(over.output.clone(), over.edge)).cloned().unwrap_or_default();
    gone[over.zone].iter().filter_map(|id| zone.iter().find(|m| m.id == **id).cloned()).collect()
}

pub struct View {
    output: SharedString,
    base: Base,
    focus: gpui::FocusHandle,
}

impl View {
    pub fn new(output: SharedString, window: &mut Window, cx: &mut Context<Self>) -> Self {
        let focus = cx.focus_handle();
        window.focus(&focus, cx);
        View { output, base: Base::default(), focus }
    }
}

impl Render for View {
    fn render(&mut self, window: &mut Window, cx: &mut Context<Self>) -> impl IntoElement {
        let look = self.base.begin(cx);
        let l = &*look;
        let Some(over) = local::of(cx).crowd.clone() else {
            self.base.end(window, cx);
            return div().into_any_element();
        };
        let entries = crowd(&over, cx);
        let gap = store::layout(cx).gap;
        let p = self.base.m.enter("crowd", 0.0, 1.0, Role::Effects).clamp(0.0, 1.0);
        let view = cx.entity_id();
        let output = self.output.clone();
        let at = Place { edge: over.edge, thick: over.thick, origin: Point::default(), form: Form::Full };
        let mut ui = Ui { l, m: &mut self.base.m, window, cx: &mut *cx, output: &output, tick: None };
        let name = ui.tr("frontend.bar.overflow.card");
        let modules: Vec<AnyElement> = entries.iter().filter_map(|m| modules::module(m, at, &mut ui)).collect();
        if let Some(ms) = ui.tick {
            self.base.tick(ms, view, cx);
        }
        self.base.end(window, cx);
        let whole = window.viewport_size();
        let radius = l.t.num("popup.radius", l.r_lg);
        let side = over.edge.is_side();
        let card = decor::surface(
            if side { kit::col() } else { kit::row() },
            "frame",
            l.c("popup.bg", l.surface),
            false,
            radius,
            l,
        )
        .id("crowd")
        .role(A11y::Group)
        .aria_label(name)
        .items_center()
        .gap(px(l.xs))
        .p(px(l.sm))
        .opacity(p)
        .on_mouse_down(MouseButton::Left, |_, _, cx| cx.stop_propagation())
        .children(modules);
        // Under the key it came from, whole on the output: the row it stands in ends where the output does.
        let middle = over.rect.center();
        let (right, low) = (middle.x > whole.width / 2.0, middle.y > whole.height / 2.0);
        let line = div().absolute().flex().map(|el| match over.edge {
            Edge::Top => el.top(over.rect.bottom() + px(gap)),
            Edge::Bottom => el.bottom(whole.height - over.rect.top() + px(gap)),
            Edge::Left => el.left(over.rect.right() + px(gap)),
            Edge::Right => el.right(whole.width - over.rect.left() + px(gap)),
        });
        let line = match (side, right, low) {
            (false, true, _) => line.right((whole.width - over.rect.right()).max(px(gap))),
            (false, false, _) => line.left(over.rect.left().max(px(gap))),
            (true, _, true) => line.bottom((whole.height - over.rect.bottom()).max(px(gap))),
            (true, _, false) => line.top(over.rect.top().max(px(gap))),
        };
        div()
            .id("crowd-away")
            .size_full()
            .relative()
            .font(l.font.clone())
            .text_color(l.c("bar.fg", l.fg))
            .track_focus(&self.focus)
            .on_mouse_down(MouseButton::Left, |_, _, cx| show(None, cx))
            .on_mouse_down(MouseButton::Right, |_, _, cx| show(None, cx))
            .on_key_down(|e, window, cx| match e.keystroke.key.as_str() {
                "escape" => show(None, cx),
                "tab" if e.keystroke.modifiers.shift => window.focus_prev(cx),
                "tab" => window.focus_next(cx),
                _ => {}
            })
            .child(line.child(card))
            .into_any_element()
    }
}

#[cfg(test)]
mod tests {
    use super::{KEY, Need, Stand::*, allot};

    fn need(full: f32, rank: u8) -> Need {
        Need { full, short: None, rank, elastic: false }
    }

    #[test]
    fn the_middle_stays_until_a_side_reaches_it() {
        let zones = [vec![need(100.0, 0)], vec![need(100.0, 2)], vec![need(300.0, 0)]];
        let (on, at) = allot(&zones, 1000.0, 2.0);
        assert!(on.iter().flatten().all(|on| *on == Full));
        assert_eq!(at, 450.0);
        // 800 long: the end's 300 and the middle's 100 leave less than half.
        assert_eq!(allot(&zones, 700.0, 2.0).1, 700.0 - 300.0 - 6.0 - 100.0);
    }

    #[test]
    fn the_crowded_sides_inner_end_goes_first_and_anchors_last() {
        let zones = [
            vec![need(50.0, 1)],
            vec![need(100.0, 2)],
            vec![need(80.0, 0), need(80.0, 0), need(80.0, 0), need(60.0, 1)],
        ];
        let all = 50.0 + 100.0 + KEY + 80.0 + 60.0 + 4.0 + 12.0;
        let (on, _) = allot(&zones, all, 2.0);
        assert_eq!(on[2], [Gone, Gone, Full, Full]);
        assert_eq!(on[0], [Full]);
        // Nothing left but the island and the keys.
        let (on, _) = allot(&zones, 200.0, 2.0);
        assert_eq!((on[1][0], on[2][3], on[0][0]), (Full, Gone, Gone));
    }

    #[test]
    fn words_give_way_before_a_module_does_and_the_elastic_ones_first() {
        let short = |full, elastic| Need { full, short: Some(30.0), rank: 0, elastic };
        let island = Need { full: 300.0, short: Some(100.0), rank: 2, elastic: true };
        let zones =
            [vec![need(100.0, 1)], vec![island], vec![short(90.0, false), short(200.0, true), short(90.0, false)]];
        // (three modules' gaps, and the zones')
        let all = |modules: f32| modules + 4.0 + 12.0;
        assert_eq!(allot(&zones, all(780.0), 2.0).0, [vec![Full], vec![Full], vec![Full, Full, Full]]);
        assert_eq!(allot(&zones, all(620.0), 2.0).0, [vec![Full], vec![Full], vec![Full, Short, Full]]);
        assert_eq!(allot(&zones, all(420.0), 2.0).0, [vec![Full], vec![Short], vec![Full, Short, Full]]);
        assert_eq!(allot(&zones, all(350.0), 2.0).0, [vec![Full], vec![Short], vec![Short, Short, Full]]);
        assert_eq!(allot(&zones, all(290.0), 2.0).0, [vec![Full], vec![Short], vec![Short, Short, Short]]);
    }
}
