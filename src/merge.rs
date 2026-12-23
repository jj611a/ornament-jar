//! Picks which touching pairs merge this step.
//!
//! The resolver only plans: the game applies the plan after the physics step
//! has finished, never from inside it. Each ornament can be in at most one
//! merge: both bodies of a chosen pair are locked before any other pair is
//! considered, so three touching equal ornaments yield exactly one merge.

use std::collections::HashSet;

/// Ornament identifier (stable for the life of one ornament).
pub type OrnamentId = u32;

#[derive(Debug, Clone, Copy, PartialEq)]
pub struct Candidate {
    pub a: OrnamentId,
    pub b: OrnamentId,
    pub level: u8,
    /// Gap between the two surfaces; smaller merges first.
    pub gap: f32,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct MergePlan {
    pub a: OrnamentId,
    pub b: OrnamentId,
    pub level: u8,
}

#[derive(Default)]
pub struct MergeResolver {
    scratch: Vec<Candidate>,
}

impl MergeResolver {
    pub fn new() -> Self {
        Self::default()
    }

    /// `locked` holds ornaments already committed to a merge (or otherwise
    /// unavailable). Chosen ornaments are added to it.
    pub fn plan(
        &mut self,
        candidates: impl IntoIterator<Item = Candidate>,
        locked: &mut HashSet<OrnamentId>,
        out: &mut Vec<MergePlan>,
    ) {
        self.scratch.clear();
        self.scratch.extend(candidates.into_iter().filter(|c| c.a != c.b));
        // Deterministic order: lowest level first (so chains resolve bottom
        // up across steps), then the closest pair, then by id.
        self.scratch.sort_by(|x, y| {
            x.level
                .cmp(&y.level)
                .then(x.gap.total_cmp(&y.gap))
                .then(x.a.min(x.b).cmp(&y.a.min(y.b)))
                .then(x.a.max(x.b).cmp(&y.a.max(y.b)))
        });
        for c in &self.scratch {
            if locked.contains(&c.a) || locked.contains(&c.b) {
                continue;
            }
            locked.insert(c.a);
            locked.insert(c.b);
            out.push(MergePlan { a: c.a, b: c.b, level: c.level });
        }
    }
}
