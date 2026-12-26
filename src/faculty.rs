//! Caller names carry Flow's role and domain words; Flow admits them to its directory.

use signal_curriculum_nexus::CallerFaculty;

pub(crate) trait NamesFaculty {
    fn is_valid_name(&self) -> bool;
}

impl NamesFaculty for CallerFaculty {
    fn is_valid_name(&self) -> bool {
        valid_word(&self.faculty_role.0) && valid_word(&self.faculty_domain.0)
    }
}

/// The spelling of a word of a Flow address: one added while it runs begins
/// with a small letter.
fn valid_word(word: &str) -> bool {
    let mut letters = word.bytes();
    letters
        .next()
        .is_some_and(|first| first.is_ascii_alphabetic())
        && letters.all(|letter| letter.is_ascii_alphanumeric())
}
