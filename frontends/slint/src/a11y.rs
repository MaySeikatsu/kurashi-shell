//! What a screen reader hears: the tree of a window as AccessKit's, over AT-SPI. Slint's own bridge is a private part of its
//! winit backend. A tree is made only while somebody listens (AccessKit asks for the first one); until then this is one
//! thread that sleeps on the session bus.

use std::cell::RefCell;
use std::collections::HashSet;

use accesskit::{
    Action, ActionData, ActionHandler, ActionRequest, ActivationHandler, DeactivationHandler, Node, NodeId, Role,
    Toggled, Tree, TreeId, TreeUpdate,
};
use accesskit_unix::Adapter;

use crate::app::{self, WindowId};
use crate::el;
use crate::tree::Flat;

const ROOT: NodeId = NodeId(0);

/// AccessKit's side of a window.
pub struct Voice(RefCell<Adapter>);

type Call = Box<dyn Fn(Box<dyn FnOnce() + Send>) + Send>;

struct Asked(Call);

impl ActivationHandler for Asked {
    fn request_initial_tree(&mut self) -> Option<TreeUpdate> {
        (self.0)(Box::new(app::refresh_all));
        None
    }
}

impl DeactivationHandler for Asked {
    fn deactivate_accessibility(&mut self) {}
}

struct Acts(WindowId, Call);

impl ActionHandler for Acts {
    fn do_action(&mut self, request: ActionRequest) {
        // (a number of ours is 32 bits wide; what is above belongs to nodes nobody can act on)
        let Ok(id) = u32::try_from(request.target_node.0) else { return };
        let (window, id) = (self.0, id as i32);
        let wish = match (request.action, request.data) {
            (Action::Click, _) => app::Wish::Press,
            (Action::Focus, _) => app::Wish::Focus,
            (Action::SetValue, Some(ActionData::Value(text))) => app::Wish::Text((&*text).into()),
            (Action::SetValue, Some(ActionData::NumericValue(v))) => app::Wish::Level(v as f32),
            _ => return,
        };
        (self.1)(Box::new(move || app::wish(window, id, wish)));
    }
}

impl Voice {
    pub fn new(window: WindowId) -> Self {
        let call = || Box::new(crate::platform::caller()) as Call;
        Voice(RefCell::new(Adapter::new(Asked(call()), Acts(window, call()), Asked(call()))))
    }

    pub fn focused(&self, is: bool) {
        self.0.borrow_mut().update_window_focus_state(is);
    }

    pub fn show(&self, flat: &Flat, focus: i32) {
        self.0.borrow_mut().update_if_active(|| tree(flat, focus));
    }
}

fn tree(flat: &Flat, focus: i32) -> TreeUpdate {
    let mut all = All { nodes: Vec::new(), used: HashSet::from([ROOT.0]) };
    let mut root = Node::new(Role::Window);
    if !flat.p.name.is_empty() {
        root.set_label(flat.p.name.as_str());
    }
    let mut kids = Vec::new();
    all.inside(flat, 1, &mut kids);
    root.set_children(kids);
    all.nodes.push((ROOT, root));
    let focus = NodeId(focus as u32 as u64);
    TreeUpdate {
        focus: if all.used.contains(&focus.0) { focus } else { ROOT },
        nodes: all.nodes,
        tree: Some(Tree::new(ROOT)),
        tree_id: TreeId::ROOT,
    }
}

struct All {
    nodes: Vec<(NodeId, Node)>,
    used: HashSet<u64>,
}

impl All {
    fn inside(&mut self, flat: &Flat, path: u64, into: &mut Vec<NodeId>) {
        let under = flat.free.iter().filter(|f| f.p.z < 0.0);
        let over = flat.free.iter().filter(|f| f.p.z >= 0.0);
        for (i, kid) in under.chain(&flat.kids).chain(over).enumerate() {
            self.node(kid, el::hashed((path, i)), into);
        }
    }

    /// A node says something or answers to something; what only lies between those is left out.
    fn node(&mut self, flat: &Flat, path: u64, into: &mut Vec<NodeId>) {
        let (p, t) = (&flat.p, &flat.t);
        let role = match (p.role, t.kind) {
            (_, 5) if t.secret => Role::PasswordInput,
            (_, 5) if t.lines > 1 => Role::MultilineTextInput,
            (_, 5) => Role::TextInput,
            (_, 6) => Role::Slider,
            (0, _) if p.tab => Role::Button,
            (0, 1 | 2 | 7) => Role::Label,
            (0, _) => return self.inside(flat, path, into),
            (r, _) => role(r),
        };
        // A field answers by the number of its focus.
        let own = if t.kind == 5 { t.id } else { p.id };
        let mut id = if own == 0 { path | 1 << 40 } else { own as u32 as u64 };
        while !self.used.insert(id) {
            id = (id | 1 << 40).wrapping_add(1);
        }
        let mut node = Node::new(role);
        if !p.name.is_empty() {
            node.set_label(p.name.as_str());
        }
        match t.kind {
            1 | 2 if role == Role::Label => node.set_value(t.text.as_str()),
            1 | 2 if p.name.is_empty() => node.set_label(t.text.as_str()),
            7 => node.set_value(&*i_slint_core::styled_text::get_raw_text(&t.rich)),
            5 => {
                if p.name.is_empty() {
                    node.set_label(t.hint.as_str());
                }
                // (a password is never said)
                if !t.secret {
                    node.set_value(t.text.as_str());
                }
                node.add_action(Action::SetValue);
                node.add_action(Action::Focus);
            }
            6 => {
                node.set_numeric_value(t.value as f64);
                node.set_min_numeric_value(0.0);
                node.set_max_numeric_value(1.0);
                node.add_action(Action::SetValue);
            }
            _ => {}
        }
        if t.off {
            node.set_disabled();
        }
        match role {
            Role::Switch | Role::CheckBox => node.set_toggled(Toggled::from(p.on)),
            Role::Tab | Role::ListBoxOption | Role::ListItem => node.set_selected(p.on),
            Role::Button if p.on => node.set_toggled(Toggled::True),
            _ => {}
        }
        if p.act {
            node.add_action(Action::Click);
        }
        if p.tab {
            node.add_action(Action::Focus);
        }
        let mut kids = Vec::new();
        self.inside(flat, path, &mut kids);
        node.set_children(kids);
        into.push(NodeId(id));
        self.nodes.push((NodeId(id), node));
    }
}

fn role(of: i32) -> Role {
    const ALL: [(el::Role, Role); 17] = [
        (el::Role::Button, Role::Button),
        (el::Role::Switch, Role::Switch),
        (el::Role::CheckBox, Role::CheckBox),
        (el::Role::ListItem, Role::ListItem),
        (el::Role::Tab, Role::Tab),
        (el::Role::TabList, Role::TabList),
        (el::Role::Group, Role::Group),
        (el::Role::Dialog, Role::Dialog),
        (el::Role::Status, Role::Status),
        (el::Role::Canvas, Role::Canvas),
        (el::Role::ListBox, Role::ListBox),
        (el::Role::ListBoxOption, Role::ListBoxOption),
        (el::Role::Tooltip, Role::Tooltip),
        (el::Role::Application, Role::Application),
        (el::Role::Navigation, Role::Navigation),
        (el::Role::Alert, Role::Alert),
        (el::Role::ComboBox, Role::ComboBox),
    ];
    ALL.iter().find(|(r, _)| *r as i32 == of).map_or(Role::Group, |(_, role)| *role)
}

#[cfg(test)]
mod tests {
    use super::*;

    fn flat(role: i32, id: i32, name: &str) -> Flat {
        let mut flat = Flat::default();
        (flat.p.role, flat.p.id, flat.p.act, flat.p.name) = (role, id, id != 0, name.into());
        flat
    }

    #[test]
    fn a_tree_has_what_speaks_once_and_never_a_password() {
        let mut secret = Flat::default();
        (secret.t.kind, secret.t.id, secret.t.secret, secret.t.text) = (5, -3, true, "hunter2".into());
        let kids = vec![flat(1, 7, "Close"), flat(1, 7, "Close too"), secret];
        let middle = Flat { kids, ..Default::default() };
        let root = Flat { kids: vec![middle], ..Default::default() };
        let update = tree(&root, -3);
        assert_eq!(update.nodes.len(), 4);
        assert_eq!(update.focus, NodeId(-3i32 as u32 as u64));
        let ids: HashSet<_> = update.nodes.iter().map(|n| n.0).collect();
        assert_eq!(ids.len(), 4);
        let top = &update.nodes.iter().find(|n| n.0 == ROOT).unwrap().1;
        assert_eq!(top.children().len(), 3);
        assert!(update.nodes.iter().all(|n| n.1.value().is_none()));
    }
}
