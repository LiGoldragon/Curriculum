//! Keep the three contexts associated by name until the registry or ref
//! watcher needs their ordered view.
use signal_curriculum_nexus::SourceRevision;

use crate::projection_types::{BeliefCheckout, ContextCheckouts, ProjectionCohort};

pub(super) struct Contexts<Value> {
    pub psyche: Value,
    pub mind: Value,
    pub field: Value,
}

impl<Value> Contexts<Value> {
    pub(super) fn ordered(self) -> [Value; 3] {
        [self.psyche, self.mind, self.field]
    }

    pub(super) fn each_ref(&self) -> Contexts<&Value> {
        Contexts {
            psyche: &self.psyche,
            mind: &self.mind,
            field: &self.field,
        }
    }

    pub(super) fn try_map<Next, Failure>(
        self,
        mut next: impl FnMut(Value) -> Result<Next, Failure>,
    ) -> Result<Contexts<Next>, Failure> {
        Ok(Contexts {
            psyche: next(self.psyche)?,
            mind: next(self.mind)?,
            field: next(self.field)?,
        })
    }

    pub(super) fn zip<Other>(self, other: Contexts<Other>) -> Contexts<(Value, Other)> {
        Contexts {
            psyche: (self.psyche, other.psyche),
            mind: (self.mind, other.mind),
            field: (self.field, other.field),
        }
    }
}

impl From<ContextCheckouts> for Contexts<BeliefCheckout> {
    fn from(checkouts: ContextCheckouts) -> Self {
        Self {
            psyche: checkouts.psyche_checkout.belief_checkout,
            mind: checkouts.mind_checkout.belief_checkout,
            field: checkouts.field_checkout.belief_checkout,
        }
    }
}

impl<'a> From<&'a ProjectionCohort> for Contexts<&'a SourceRevision> {
    fn from(cohort: &'a ProjectionCohort) -> Self {
        Self {
            psyche: &cohort.psyche_revision.0,
            mind: &cohort.mind_revision.0,
            field: &cohort.field_revision.0,
        }
    }
}
