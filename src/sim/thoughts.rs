//! Questions put to the LLM that aren't any one person's: what a settlement
//! takes for granted, how a plan breaks into tasks, what happened today. Each
//! is a task and a context, answered by a JSON object.

use super::{Request, Sim};
use glam::Vec3;
use serde::{Deserialize, Serialize};
use serde_json::Value;

/// What an answer is for.
#[derive(Clone, Debug, Serialize, Deserialize)]
pub enum Thought {
    Culture { at: [f32; 2] },
    Plan { plan: u64, #[serde(default)] again: bool },
    Page { place: usize, day: i64 },
}

impl Sim {
    /// Ask. It waits its turn like everything else, and matters a good deal.
    pub(super) fn think(&mut self, what: Thought, task: &str, context: String, at: Vec3) {
        self.thought_next += 1;
        let id = self.thought_next;
        self.thoughts.insert(id, what);
        self.request_weighted(Request::Think { id, task: task.to_string(), context }, at, 0.9);
    }

    pub fn on_thought(&mut self, id: u64, result: Result<Value, String>) {
        let Some(what) = self.thoughts.remove(&id) else { return };
        let v = match result {
            Ok(v) => v,
            Err(e) => {
                crate::log::error(format!("a thought failed: {e}"));
                // A garbled answer gets one more go.
                if let Thought::Plan { plan, again: false } = what {
                    let context = self.plan_context_for(plan);
                    let at = self.plans.get(plan).map(|p| p.place()).unwrap_or_default();
                    self.think(Thought::Plan { plan, again: true }, "plan", context, at);
                } else if let Thought::Plan { plan, .. } = what {
                    self.lapse(plan, "nobody could say how");
                }
                return;
            }
        };
        match what {
            Thought::Culture { at } => self.on_culture(at, &v),
            Thought::Plan { plan, .. } => self.on_plan_written(plan, &v),
            Thought::Page { place, day } => self.on_page(place, day, &v),
        }
    }
}
