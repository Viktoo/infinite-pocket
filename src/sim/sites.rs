//! Sites: what is too big to appear whole goes up over time. A character's
//! `make` of something large starts as a thing cut away above the height it
//! has reached; whoever works at it raises that height. The cut is the same one
//! any deed can make, on the GPU and in collision alike, so this works on any
//! shape anyone ever wrote and adds no new kinds to the shader. Left alone, it
//! stays half built.

use super::things::ThingId;
use super::{ActorId, Note, Sim};
use serde::{Deserialize, Serialize};
use serde_json::json;

/// Anything smaller than this (m) is made in a go.
const SMALL: f32 = 0.95;
/// How far above its top the cut block reaches, against the shape's size.
const BIG: f32 = 4.0;

#[derive(Clone, Debug, Serialize, Deserialize, PartialEq)]
pub struct Site {
    /// How far up, 0..1.
    pub progress: f32,
    /// How much work it is in all (person, game hours).
    pub hours: f32,
    /// The craft it exercises, if anyone said.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub craft: Option<String>,
}

impl Sim {
    /// Something large a character made stands to be built: from now on
    /// it is a site. Returns the thing, if it is big enough to be one.
    pub fn begin_site(&mut self, by: i64, instance: i64) -> Option<ThingId> {
        let p = self.snap.instances.iter().find(|p| p.id == instance)?.clone();
        let ty = self.snap.type_of(p.type_id)?.clone();
        let r = ty.radius() * p.scale;
        if r < SMALL || !ty.solid {
            return None;
        }
        let id = self.promote_instance(instance)?;
        let hours = (r * r * 0.8).clamp(0.4, 30.0);
        let craft = self.cast.get(by).and_then(|n| n.last_craft.clone());
        let maker = ActorId::Npc(by).code();
        if let Some(t) = self.things.get_mut(id) {
            t.origin.site = Some(Site { progress: 0.03, hours, craft });
            t.origin.owner = Some(maker);
            t.anchored = true;
            t.shape.cuts.insert(0, [0.0, 0.0, 0.0, 0.0]);
        }
        self.show_site(id);
        Some(id)
    }

    /// Cut it away above how far it has come.
    fn show_site(&mut self, id: ThingId) {
        let Some(t) = self.things.get(id) else { return };
        let Some(ty) = self.snap.type_of(t.type_id).cloned() else { return };
        let Some(progress) = t.origin.site.as_ref().map(|s| s.progress) else { return };
        let (bottom, top) = (ty.bottom, ty.top.max(ty.bottom + 0.1));
        let big = (top - bottom).max(ty.radius()) * BIG;
        let at = bottom + (top - bottom) * progress;
        if let Some(t) = self.things.get_mut(id) {
            if let Some(c) = t.shape.cuts.first_mut() {
                *c = [0.0, at + big, 0.0, -big];
            }
            t.dirty = true;
        }
    }

    /// Someone puts this much work (game seconds) into it. True when it is finished.
    pub fn work_site(&mut self, id: ThingId, who: i64, secs: f32) -> bool {
        let band = self.things.get(id).and_then(|t| t.origin.site.as_ref()).and_then(|s| s.craft.as_deref()).map(|c| self.skill_band(who, c)).unwrap_or(0);
        let rate = 1.0 + band as f32 * 0.5;
        let hour = super::headless::hour_s() as f32;
        let craft = self.things.get(id).and_then(|t| t.origin.site.as_ref()).and_then(|s| s.craft.clone());
        let Some(s) = self.things.get_mut(id).and_then(|t| t.origin.site.as_mut()) else { return true };
        let d = secs * rate / hour / s.hours.max(0.05);
        s.progress = (s.progress + d).min(1.0);
        let done = s.progress >= 1.0;
        // An hour's work is an hour's practice.
        if let Some(craft) = craft {
            if self.rand() < secs / hour {
                self.practise(who, &craft);
            }
        }
        if done {
            self.finish_site(id);
        } else {
            self.show_site(id);
        }
        done
    }

    fn finish_site(&mut self, id: ThingId) {
        let name = self.thing_name(id);
        let Some(t) = self.things.get_mut(id) else { return };
        t.origin.site = None;
        if !t.shape.cuts.is_empty() {
            t.shape.cuts.remove(0);
        }
        t.dirty = true;
        let at = t.pos;
        let by = t.origin.made_by.clone().unwrap_or_default();
        self.note_near(at, 60.0, Note::Notable(format!("The {name} is finished.")));
        self.event("site_done", None, Some(format!("thing:{id}")), format!("the {name} {by} began is finished"), Some(at), json!({}));
        self.witness(at, 50.0, &format!("The {name} is finished."), 0.5, &[]);
    }

    /// How far along anything being built here is, for planners.
    pub fn sites_line(&self, at: glam::Vec3) -> Option<String> {
        let list: Vec<String> = self.things.live().filter(|t| (t.pos - at).length() < 130.0).filter_map(|t| t.origin.site.as_ref().map(|s| format!("a {} ({:.0}% done)", self.thing_name(t.id), s.progress * 100.0))).take(6).collect();
        (!list.is_empty()).then(|| list.join(", "))
    }
}
