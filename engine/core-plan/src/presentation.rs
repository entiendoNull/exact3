//! Literal UIKit policies are resolved once per plan. Dynamic scale, opacity and
//! dimensions continue to come from the mounted row, including in keyed lists.
use crate::sites::{enclosing, literal_prop};
use exact_motion::{Easing, Property, TimingFunction, TransitionProperty, Transitions};
use exact_plan::{BindingKind, BindingsRow, EventKind, NodesId, Opcode, Plan, StrId};
use exact_schema::{PropId, StyleId};

#[derive(Debug, Default, Clone, Copy)]
pub struct Presentation {
    pub continuous: bool,
    /// 0 = default, 1 = none, 2 = pan-x, 3 = pan-y.
    pub touch: u32,
    /// Bits 0..3 select scale, opacity, translate and height respectively.
    pub transitions: u32,
    pub duration: f32,
    pub curve: u32,
    /// A handle carries the distance to its ancestor, never a global id.
    pub depth: u32,
    pub photo: bool,
    pub target: bool,
}

pub fn selects(b: &BindingsRow) -> bool {
    match b.kind {
        BindingKind::Prop => matches!(
            PropId::from_wire(b.id),
            Some(PropId::HeightDragFor | PropId::TransformDragFor)
        ),
        BindingKind::Style => matches!(
            StyleId::from_bit(b.id.into()),
            Some(
                StyleId::CornerShape | StyleId::TouchAction | StyleId::Transition | StyleId::Scale
            )
        ),
    }
}

impl Presentation {
    pub fn styled(self) -> bool {
        self.continuous || self.touch != 0 || self.transitions != 0 || self.target
    }

    fn transition(&mut self, text: &str) -> Option<()> {
        let rows = Transitions::parse(text).ok()?;
        let mut mask = 0;
        for row in rows.0 {
            let property = match row.property {
                TransitionProperty::Property(Property::Scale) => 1,
                TransitionProperty::Property(Property::Opacity) => 2,
                TransitionProperty::Property(Property::Translate) => 4,
                TransitionProperty::Property(Property::Height) => 8,
                _ => return None,
            };
            let curve = match row.timing {
                TimingFunction::Easing(Easing::Linear) => 0,
                TimingFunction::Easing(Easing::Ease) => 1,
                TimingFunction::Easing(Easing::EaseIn) => 2,
                TimingFunction::Easing(Easing::EaseOut) => 3,
                TimingFunction::Easing(Easing::EaseInOut) => 4,
                _ => return None,
            };
            let duration = row.duration as f32;
            if row.delay != 0.0
                || !duration.is_finite()
                || (mask != 0 && (duration != self.duration || curve != self.curve))
            {
                return None;
            }
            self.curve = curve;
            self.duration = duration;
            mask |= property;
        }
        self.transitions = mask;
        Some(())
    }

    fn style(&mut self, plan: &Plan, b: &BindingsRow) -> Option<()> {
        let id = StyleId::from_bit(b.id.into())?;
        if id == StyleId::Scale {
            return Some(());
        }
        let text = plan.str(StrId(crate::direct(plan.code(b.expr), Opcode::Str)?));
        match id {
            StyleId::TouchAction => {
                self.touch = match text {
                    "auto" => 0,
                    "none" => 1,
                    "pan-x" => 2,
                    "pan-y" => 3,
                    _ => return None,
                }
            }
            StyleId::CornerShape => {
                self.continuous = match text {
                    "squircle" | "-exact-continuous" => true,
                    "round" => false,
                    _ => return None,
                }
            }
            StyleId::Transition => return self.transition(text),
            _ => return None,
        }
        Some(())
    }
}

pub fn carries(plan: &Plan, binding: &BindingsRow) -> bool {
    binding.kind == BindingKind::Style
        && selects(binding)
        && Presentation::default().style(plan, binding).is_some()
}

fn drag(plan: &Plan, handle: NodesId, photo: bool) -> Option<(NodesId, u32)> {
    let node = plan.node(handle);
    let prop = if photo {
        PropId::TransformDragFor
    } else {
        PropId::HeightDragFor
    };
    let name = literal_prop(plan, &node, prop)?;
    let hears = |kind| node.handlers.iter().any(|h| plan.handler(h).event == kind);
    if !(if photo {
        hears(EventKind::Transformrelease) && hears(EventKind::Transformgeometry)
    } else {
        hears(EventKind::Heightrelease)
    }) {
        return None;
    }
    let mut parent = handle;
    let mut found = None;
    for depth in 1..=plan.nodes.len() as u32 {
        let Some(id) = enclosing(plan, parent) else {
            break;
        };
        parent = id;
        if literal_prop(plan, &plan.node(id), PropId::Id) == Some(name) {
            if found.is_some() || (photo && enclosing(plan, id).is_none()) {
                return None;
            }
            found = Some((id, depth));
        }
    }
    found
}

/// A missing, ambiguous or computed target must not leave an inert handle.
pub fn invalid_handles(plan: &Plan) -> impl Iterator<Item = (u32, &'static str)> + '_ {
    plan.nodes.iter().enumerate().filter_map(|(i, node)| {
        let prop = |id: PropId| {
            node.bindings
                .iter()
                .map(|b| plan.binding(b))
                .any(|b| b.kind == BindingKind::Prop && b.id == id as u16)
        };
        let photo = prop(PropId::TransformDragFor);
        let sheet = prop(PropId::HeightDragFor);
        let geometry = node
            .handlers
            .iter()
            .any(|h| plan.handler(h).event == EventKind::Transformgeometry);
        if !photo && !sheet && !geometry {
            return None;
        }
        let handle = NodesId(i as u32);
        if photo == sheet || photo != geometry || drag(plan, handle, photo).is_none() {
            return Some((
                handle.0,
                if photo || geometry {
                    "transformDragFor"
                } else {
                    "heightDragFor"
                },
            ));
        }
        None
    })
}

pub fn resolve(plan: &Plan) -> Vec<Presentation> {
    let mut rows = vec![Presentation::default(); plan.nodes.len()];
    for (i, node) in plan.nodes.iter().enumerate() {
        for b in node
            .bindings
            .iter()
            .map(|id| plan.binding(id))
            .filter(selects)
        {
            if b.kind == BindingKind::Style {
                rows[i].style(plan, &b);
            } else {
                let photo = b.id == PropId::TransformDragFor as u16;
                if let Some((target, depth)) = drag(plan, NodesId(i as u32), photo) {
                    rows[target.0 as usize].target = true;
                    rows[i].depth = depth;
                    rows[i].photo = photo;
                }
            }
        }
    }
    rows
}
