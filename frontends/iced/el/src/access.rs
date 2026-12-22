//! What a window says to a screen reader: AccessKit's tree, gathered while a frame is drawn. iced 0.14 has none, so a window
//! that names a role holds an adapter of its own. Until something on the session's bus asks, nothing is gathered.

use std::sync::{
    Arc,
    atomic::{AtomicBool, Ordering},
};

use accesskit::{
    Action, ActionHandler, ActionRequest, ActivationHandler, DeactivationHandler, Node, NodeId, Rect, Role,
    Toggled, Tree, TreeId, TreeUpdate,
};
use futures::{StreamExt, channel::mpsc};
use rustc_hash::FxHashSet;

use crate::{App, Bounds, FocusHandle, SharedString, Window};

const ROOT: NodeId = NodeId(0);

/// What an element says it is.
#[derive(Default)]
pub(crate) struct Said {
    pub role: Option<Role>,
    pub label: Option<SharedString>,
    pub placeholder: Option<SharedString>,
    pub selected: Option<bool>,
    pub expanded: Option<bool>,
    pub toggled: Option<Toggled>,
    pub value: Option<f64>,
    pub least: Option<f64>,
    pub most: Option<f64>,
}

/// The tree of one frame, while it is drawn.
pub(crate) struct Gathered {
    nodes: Vec<(NodeId, Node)>,
    /// The nodes the next one lies in, the innermost last.
    open: Vec<usize>,
    ids: FxHashSet<u64>,
    focus: NodeId,
    pub places: Vec<(NodeId, Bounds, Option<FocusHandle>)>,
}

impl Gathered {
    pub fn new() -> Self {
        Gathered {
            nodes: vec![(ROOT, Node::new(Role::Window))],
            open: vec![0],
            ids: FxHashSet::from_iter([0]),
            focus: ROOT,
            places: Vec::new(),
        }
    }

    fn add(&mut self, key: Option<u64>, mut node: Node, at: Bounds) -> NodeId {
        let parent = self.open.last().copied().unwrap_or(0);
        // (one without an id is known by where it is)
        let mut id = key.unwrap_or_else(|| {
            let of = self.nodes[parent].1.children().len() as u64;
            (self.nodes[parent].0.0 ^ of.wrapping_add(1)).wrapping_mul(0x9e37_79b9_7f4a_7c15)
        });
        while !self.ids.insert(id) {
            id = id.wrapping_add(1);
        }
        let (a, b) = (at.origin, at.size);
        node.set_bounds(Rect {
            x0: a.x.0.into(),
            y0: a.y.0.into(),
            x1: (a.x.0 + b.width.0).into(),
            y1: (a.y.0 + b.height.0).into(),
        });
        self.nodes[parent].1.push_child(NodeId(id));
        self.nodes.push((NodeId(id), node));
        NodeId(id)
    }

    /// An element begins; what is drawn until [`Gathered::close`] lies in it.
    pub fn open(
        &mut self,
        said: &Said,
        key: Option<u64>,
        at: Bounds,
        focus: Option<(&FocusHandle, bool)>,
        pressed: bool,
    ) {
        let mut node = Node::new(said.role.unwrap_or(Role::Group));
        if let Some(text) = &said.label {
            node.set_label(text.to_string());
        }
        if let Some(text) = &said.placeholder {
            node.set_placeholder(text.to_string());
        }
        if let Some(on) = said.selected {
            node.set_selected(on);
        }
        if let Some(on) = said.expanded {
            node.set_expanded(on);
        }
        if let Some(on) = said.toggled {
            node.set_toggled(on);
        }
        if let Some(v) = said.value {
            node.set_numeric_value(v);
        }
        if let Some(v) = said.least {
            node.set_min_numeric_value(v);
        }
        if let Some(v) = said.most {
            node.set_max_numeric_value(v);
        }
        if pressed {
            node.add_action(Action::Click);
        }
        if focus.is_some() {
            node.add_action(Action::Focus);
        }
        let id = self.add(key, node, at);
        if focus.is_some_and(|f| f.1) {
            self.focus = id;
        }
        self.places.push((id, at, focus.map(|f| f.0.clone())));
        self.open.push(self.nodes.len() - 1);
    }

    pub fn close(&mut self) {
        self.open.pop();
    }

    /// A text; inside something with a name of its own it is that name's looks.
    pub fn text(&mut self, text: &str, at: Bounds) {
        let named = self.open.last().is_some_and(|i| *i > 0 && self.nodes[*i].1.label().is_some());
        if !named {
            let mut node = Node::new(Role::Label);
            node.set_value(text);
            self.add(None, node, at);
        }
    }

    fn tree(self) -> TreeUpdate {
        TreeUpdate { nodes: self.nodes, tree: Some(Tree::new(ROOT)), tree_id: TreeId::ROOT, focus: self.focus }
    }
}

enum Asked {
    Tree,
    Act(ActionRequest),
}

/// The adapter's side of it, on its own thread.
struct Ear {
    on: Arc<AtomicBool>,
    tell: mpsc::UnboundedSender<Asked>,
}

impl ActivationHandler for Ear {
    fn request_initial_tree(&mut self) -> Option<TreeUpdate> {
        self.on.store(true, Ordering::Release);
        let _ = self.tell.unbounded_send(Asked::Tree);
        None
    }
}
impl DeactivationHandler for Ear {
    fn deactivate_accessibility(&mut self) {
        self.on.store(false, Ordering::Release);
    }
}
impl ActionHandler for Ear {
    fn do_action(&mut self, request: ActionRequest) {
        let _ = self.tell.unbounded_send(Asked::Act(request));
    }
}

pub(crate) struct Access {
    adapter: accesskit_unix::Adapter,
    on: Arc<AtomicBool>,
}

impl Access {
    pub fn new(window: &Window, cx: &mut App) -> Self {
        let on = Arc::new(AtomicBool::new(false));
        let (tell, mut asked) = mpsc::unbounded();
        let ear = || Ear { on: on.clone(), tell: tell.clone() };
        let adapter = accesskit_unix::Adapter::new(ear(), ear(), ear());
        let window = window.window_handle();
        // (it ends with the window: the adapter holds the senders)
        cx.spawn(async move |cx| {
            while let Some(asked) = asked.next().await {
                let _ = window.update(cx, |window, cx| match asked {
                    Asked::Tree => window.refresh(),
                    Asked::Act(request) => window.asked(request.target_node, request.action, cx),
                });
            }
        })
        .detach();
        Access { adapter, on }
    }

    pub fn on(&self) -> bool {
        self.on.load(Ordering::Acquire)
    }

    pub fn tell(&mut self, frame: Gathered) {
        self.adapter.update_if_active(|| frame.tree());
    }

    pub fn focused(&mut self, on: bool) {
        self.adapter.update_window_focus_state(on);
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::{point, px, size};

    #[test]
    fn a_named_button_swallows_its_text_and_a_plain_box_does_not() {
        let at = Bounds::new(point(px(1.0), px(2.0)), size(px(30.0), px(40.0)));
        let mut g = Gathered::new();
        let list = Said { role: Some(Role::List), ..Default::default() };
        g.open(&list, Some(7), at, None, false);
        g.text("Heading", at);
        let button = Said { role: Some(Role::Button), label: Some("Play".into()), ..Default::default() };
        g.open(&button, Some(7), at, None, true);
        g.text("play_arrow", at);
        g.close();
        g.close();
        g.text("Outside", at);
        let tree = g.tree();
        let said: Vec<_> = tree.nodes.iter().map(|(_, n)| (n.role(), n.label().or(n.value()))).collect();
        assert_eq!(
            said,
            [
                (Role::Window, None),
                (Role::List, None),
                (Role::Label, Some("Heading")),
                (Role::Button, Some("Play")),
                (Role::Label, Some("Outside")),
            ]
        );
        // (the same key twice is two nodes)
        let ids: std::collections::HashSet<_> = tree.nodes.iter().map(|n| n.0).collect();
        assert_eq!(ids.len(), 5);
        assert_eq!(tree.nodes[1].1.children().len(), 2);
        assert_eq!(tree.nodes[0].1.children().len(), 2);
        assert!(tree.nodes[3].1.supports_action(Action::Click));
    }
}
