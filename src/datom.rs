//! Curriculum's own files, and what it prints, as datom text.

use crate::registry::{invalid, unreadable};
use datom_codec::{
    Actualizing, Budget, Composing, Datom, Datomizable, Error, ErrorKind, ErrorRaising, Potential,
    Variantizing,
};
use protos::{Protosizable, ReaderBudget, Textualizable};
use signal_curriculum_nexus::{Diagnostic, SourceFailure, SourceFault};
use std::path::Path;

/// `text` as the value it writes, or what the Datom reader says of it.
pub fn read<T: Composing>(text: &str) -> Result<T, Diagnostic> {
    read_within(text, [])
}

/// The value the file at `path` writes.
pub fn read_file<T: Composing>(path: &Path) -> Result<T, SourceFailure> {
    read_file_within(path, [])
}

/// The value the file at `path` writes inside `variants`, each in the one
/// before it.
pub fn read_file_within<'a, T: Composing>(
    path: &Path,
    variants: impl IntoIterator<Item = &'a str>,
) -> Result<T, SourceFailure> {
    let text = std::fs::read_to_string(path).map_err(unreadable(path))?;
    read_within(&text, variants).map_err(unparsable(path))
}

/// The failure of a file whose text the Datom reader did not take.
pub fn unparsable(path: &Path) -> impl FnOnce(Diagnostic) -> SourceFailure + '_ {
    move |diagnostic| invalid(path, SourceFault::DeclarationsUnparsable(diagnostic))
}

/// The value `text` writes inside `variants`. A text is read to its end,
/// however long it is.
fn read_within<'a, T: Composing>(
    text: &str,
    variants: impl IntoIterator<Item = &'a str>,
) -> Result<T, Diagnostic> {
    let mut budget = Budget {
        remaining: i64::MAX,
        reader: ReaderBudget::try_from(text.len()).expect("a text no longer than memory"),
        depth: 0,
        maximum_depth: i64::MAX,
    };
    let reading = || {
        let Whole(whole) = Potential::from(text).actualize(&mut budget)?;
        let mut datom = &whole;
        for variant in variants {
            let (found, inside) = datom.variant(&mut budget, "Variant")?;
            if found != variant {
                return Err(Error::composition(
                    datom.path.clone(),
                    ErrorKind::Variant {
                        expected: variant.to_owned(),
                        found: found.to_owned(),
                    },
                ));
            }
            datom = inside;
        }
        T::compose(datom, &mut budget)
    };
    reading().map_err(|error| Diagnostic(written(&error)))
}

/// A datom as it was read, whatever it writes.
struct Whole(Datom);

impl Composing for Whole {
    fn compose(datom: &Datom, _budget: &mut Budget) -> Result<Self, Error> {
        Ok(Self(datom.clone()))
    }
}

/// A value as its datom text.
pub fn written(value: &impl Datomizable) -> String {
    value.datomize(vec![]).protosize().textualize()
}
