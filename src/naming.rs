//! The name the shared serving knows Curriculum by. It names Curriculum's
//! four sockets in its place's runtime directory, `curriculum.sock`,
//! `curriculum-meta.sock` and the translator's two, the file its Matrix is
//! kept in, and the file its CLIs read their place from,
//! `$XDG_CONFIG_HOME/nexus/curriculum.datom`, or
//! `~/.config/nexus/curriculum.datom` when that variable is unset.

use datom_codec::Datomizable;
use nexus_exchange::{ComponentName, ComponentTitle, Named};
use protos::{Protos, Protosizable};

/// A nonempty Datom bare string without control characters, as edition names require.
pub(crate) fn bare_name(name: &str) -> bool {
    !name.chars().any(char::is_control)
        && matches!(
            name.to_owned().datomize(Vec::new()).protosize(),
            Protos::Bare { .. }
        )
}

/// The Curriculum Nexus, as the shared serving names it.
pub struct CurriculumNexus;

impl Named for CurriculumNexus {
    fn name() -> ComponentName {
        ComponentName("curriculum".into())
    }

    fn title() -> ComponentTitle {
        ComponentTitle("Curriculum".into())
    }
}
