//! Curriculum's translator as the shared serving runs it: what it names, and
//! nothing else. Its public and meta text go over Curriculum's two
//! contracts, each call carried as it was read and each answer written back
//! as it came. It keeps nothing: the budget its text is read within is the
//! shared serving's, from its bootstrap.

use meta_signal_curriculum_nexus as meta;
use nexus::{Rejection, Unobserved};
use signal_curriculum_nexus::Input;
use translator_contract::Emittable;
use translator_serving::{Translating, Translator};

use crate::naming::CurriculumNexus;

/// Curriculum's translator process: it speaks text for the Nexus.
pub struct CurriculumTranslator;

impl Translator for CurriculumTranslator {
    type Component = CurriculumNexus;
}

impl Translating for CurriculumTranslator {
    type PublicCall = Input;
    type MetaCall = meta::Input;
    type Emission = NoEmission;
}

/// Curriculum asks nothing of the world. The shared serving wants every
/// translator to name an emission; this one is never sent, and is refused if
/// it is.
#[derive(rkyv::Archive, rkyv::Serialize, rkyv::Deserialize)]
pub struct NoEmission;

impl Emittable for NoEmission {
    type Outcome = ();

    fn emit(&self) -> Result<(), Unobserved> {
        Err(Unobserved::Rejection(Rejection::Unadmitted))
    }
}
