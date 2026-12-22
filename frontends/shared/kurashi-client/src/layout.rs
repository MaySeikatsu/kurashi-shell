//! `runtime.layout` typed (PROTOCOL §3.1): where every edge surface stands. A frontend draws what it says and derives
//! no inset, join or zone of its own.

use std::collections::HashMap;

use serde::Deserialize;
use serde_json::Value;

#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash)]
pub enum Edge {
    Top,
    Bottom,
    Left,
    Right,
}

impl Edge {
    /// In mapping order: the holders of the top and bottom zones are mapped first, the sides run between them.
    pub const ALL: [Edge; 4] = [Edge::Top, Edge::Bottom, Edge::Left, Edge::Right];

    pub fn name(self) -> &'static str {
        match self {
            Edge::Top => "top",
            Edge::Bottom => "bottom",
            Edge::Left => "left",
            Edge::Right => "right",
        }
    }

    pub fn parse(name: &str) -> Option<Edge> {
        Edge::ALL.into_iter().find(|e| e.name() == name)
    }

    /// A bar there runs down the screen.
    pub fn is_side(self) -> bool {
        matches!(self, Edge::Left | Edge::Right)
    }
}

#[derive(Debug, Clone, Default, PartialEq, Deserialize)]
#[serde(default)]
pub struct Bands {
    pub top: f32,
    pub bottom: f32,
    pub left: f32,
    pub right: f32,
}

impl Bands {
    pub fn of(&self, edge: Edge) -> f32 {
        match edge {
            Edge::Top => self.top,
            Edge::Bottom => self.bottom,
            Edge::Left => self.left,
            Edge::Right => self.right,
        }
    }
}

#[derive(Debug, Clone, Default, PartialEq, Deserialize)]
#[serde(default)]
pub struct Frame {
    pub on: bool,
    pub thickness: f32,
    pub radius: f32,
    pub screen_radius: f32,
    pub reserve: bool,
    pub band: Bands,
}

/// One module of a zone.
#[derive(Debug, Clone, Default, PartialEq, Deserialize)]
#[serde(default)]
pub struct Module {
    pub id: String,
    /// `core` or `mod`.
    pub kind: String,
    #[serde(rename = "mod")]
    pub mod_id: Option<String>,
    pub provide: Option<String>,
    pub group: Option<String>,
    pub reason: Option<String>,
}

#[derive(Debug, Clone, Default, PartialEq, Deserialize)]
#[serde(default)]
pub struct Zones {
    pub start: Vec<Module>,
    pub center: Vec<Module>,
    pub end: Vec<Module>,
}

impl Zones {
    pub fn is_empty(&self) -> bool {
        self.start.is_empty() && self.center.is_empty() && self.end.is_empty()
    }
}

#[derive(Debug, Clone, Default, PartialEq, Deserialize)]
#[serde(default)]
pub struct Span {
    pub start: f32,
    pub end: f32,
}

/// What stands on one edge.
#[derive(Debug, Clone, Default, PartialEq, Deserialize)]
#[serde(default)]
pub struct EdgeLayout {
    pub bar: bool,
    pub size: f32,
    /// `dynamic`, `connected` or `floating`.
    pub draw: String,
    /// `always`, `hover`, `empty_desktop` or `hidden`.
    pub visibility: String,
    pub inset: f32,
    pub reserve: f32,
    /// The one surface that sets the edge's exclusive zone.
    pub holder: String,
    pub zones: Zones,
    pub span: Span,
}

#[derive(Debug, Clone, Default, PartialEq, Deserialize)]
#[serde(default)]
pub struct Dock {
    pub on: bool,
    pub edge: String,
    pub draw: String,
    pub visibility: String,
    pub inset: f32,
    pub reserve: f32,
    pub joins: Option<String>,
    pub radius: f32,
}

#[derive(Debug, Clone, Default, PartialEq, Deserialize)]
#[serde(default)]
pub struct Joins {
    pub start: Option<String>,
    pub end: Option<String>,
    pub outer: Option<String>,
}

#[derive(Debug, Clone, Default, PartialEq, Deserialize)]
#[serde(default)]
pub struct Sidebar {
    pub draw: String,
    pub visibility: String,
    pub width: f32,
    /// A top or bottom sidebar's reach, % of the output's height.
    pub height: f32,
    /// Its share of the edge, %; the whole edge without one.
    pub length: Option<f32>,
    pub inset: f32,
    pub reserve: f32,
    pub reserve_open: f32,
    pub radius: f32,
    pub span: Span,
    pub joins: Joins,
    pub zone: Option<String>,
}

#[derive(Debug, Clone, Default, PartialEq, Deserialize)]
#[serde(default)]
pub struct Island {
    pub edge: String,
    pub zone: String,
    pub host: String,
    pub draw: String,
}

#[derive(Debug, Clone, Default, PartialEq, Deserialize)]
#[serde(default)]
pub struct OutputLayout {
    pub frame: Frame,
    pub edges: HashMap<String, EdgeLayout>,
    pub dock: Dock,
    pub sidebars: HashMap<String, Sidebar>,
    pub island: Option<Island>,
    pub unplaced: Vec<Module>,
}

impl OutputLayout {
    pub fn edge(&self, edge: Edge) -> Option<&EdgeLayout> {
        self.edges.get(edge.name())
    }

    /// The edge's bar, where one stands.
    pub fn bar(&self, edge: Edge) -> Option<&EdgeLayout> {
        self.edge(edge).filter(|e| e.bar)
    }

    pub fn sidebar(&self, side: &str) -> Option<&Sidebar> {
        self.sidebars.get(side)
    }
}

#[derive(Debug, Clone, PartialEq, Deserialize)]
#[serde(default)]
pub struct Layout {
    pub draw: String,
    pub reveal_delay_ms: f32,
    pub gap: f32,
    pub join_radius: f32,
    pub screen_radius: f32,
    pub bar_size: f32,
    pub outputs: HashMap<String, OutputLayout>,
}

impl Default for Layout {
    /// Before the daemon has spoken: one bar at the top, so that a frontend without a daemon can say so.
    fn default() -> Self {
        let bar = EdgeLayout {
            bar: true,
            size: 32.0,
            draw: "dynamic".into(),
            visibility: "always".into(),
            reserve: 32.0,
            holder: "bar".into(),
            ..Default::default()
        };
        let any = OutputLayout {
            edges: HashMap::from([("top".to_owned(), bar)]),
            ..Default::default()
        };
        Layout {
            draw: "dynamic".into(),
            reveal_delay_ms: 250.0,
            gap: 8.0,
            join_radius: 16.0,
            screen_radius: 0.0,
            bar_size: 32.0,
            outputs: HashMap::from([("*".to_owned(), any)]),
        }
    }
}

impl Layout {
    pub fn read(doc: Option<&Value>) -> Layout {
        doc.and_then(|d| match Layout::deserialize(d) {
            Ok(layout) => Some(layout),
            Err(e) => {
                log::warn!("kurashi-client: runtime.layout: {e}");
                None
            }
        })
        .unwrap_or_default()
    }

    /// The output's layout; the `"*"` entry for one the daemon does not know yet.
    pub fn of(&self, output: &str) -> OutputLayout {
        self.outputs
            .get(output)
            .or_else(|| self.outputs.get("*"))
            .cloned()
            .unwrap_or_default()
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn without_a_document_one_bar_stands_at_the_top() {
        let l = Layout::read(None).of("DP-1");
        assert!(l.bar(Edge::Top).is_some());
        assert!(l.bar(Edge::Left).is_none());
    }
}
