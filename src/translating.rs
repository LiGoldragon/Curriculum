//! Curriculum's translator as the shared serving runs it: what it names, and
//! nothing else. Its public and meta text go over Curriculum's two
//! contracts, each call carried as it was read and each answer written back
//! as it came. Its one emission, the refresh program, is run by the
//! emission's own `Emittable`. It keeps nothing: the budget its text is
//! read within is the shared serving's, from its bootstrap.

use meta_signal_curriculum_nexus as meta;
use signal_curriculum_nexus::Input;
use translator_serving::{Translating, Translator};

use crate::emission::Emission;
use crate::naming::CurriculumNexus;

/// Curriculum's translator process: it speaks text for the Nexus, and runs
/// the refresh program when the Nexus asks.
pub struct CurriculumTranslator;

impl Translator for CurriculumTranslator {
    type Component = CurriculumNexus;
}

impl Translating for CurriculumTranslator {
    type PublicCall = Input;
    type MetaCall = meta::Input;
    type Emission = Emission;
}
