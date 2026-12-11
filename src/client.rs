//! What the offline tools share of datom: an output written as its text, a
//! codec failure as the tools' error, and text read within a budget.

use datom_codec::{Actualizing, Budget, Composing, Datomizable, Potential};
use protos::{Protosizable, ReaderBudget, Textualizable};
use thiserror::Error;

#[derive(Debug, Error)]
pub enum ClientError {
    #[error("exactly one inline Datom request is accepted")]
    Arguments,
    #[error("request parsing failed: {0}")]
    Datom(String),
}

pub trait PresentsOutput {
    fn datom_text(&self) -> String;
}

impl<T: Datomizable> PresentsOutput for T {
    fn datom_text(&self) -> String {
        self.datomize(vec![]).protosize().textualize()
    }
}

pub(crate) trait DatomFaulting {
    fn datom_fault(self) -> ClientError;
}

impl DatomFaulting for datom_codec::Error {
    fn datom_fault(self) -> ClientError {
        ClientError::Datom(self.datomize(vec![]).protosize().textualize())
    }
}

pub(crate) trait BudgetedActualizing<T> {
    fn actualize_with_limit(&mut self, limit: i64) -> Result<T, datom_codec::Error>;
}

impl<T: Composing> BudgetedActualizing<T> for Potential<T> {
    fn actualize_with_limit(&mut self, limit: i64) -> Result<T, datom_codec::Error> {
        self.actualize(&mut Budget {
            remaining: limit,
            reader: ReaderBudget::try_from(usize::try_from(limit).expect("positive fixed budget"))
                .expect("a constant reader budget"),
            depth: 0,
            maximum_depth: limit,
        })
    }
}
