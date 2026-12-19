//! The greetings Curriculum's two sockets greet with: the public socket's is
//! the digest of the ordinary contract's Signal, the meta socket's the meta
//! contract's. A move of either is a wire change, so each is pinned.

use meta_signal_curriculum_nexus as meta;
use signal::{ContractDigest, Greeting as _};
use signal_curriculum_nexus as public;

#[test]
fn the_public_socket_greets_with_the_ordinary_contracts_digest() {
    assert_eq!(
        public::Input::greeting().contract_digest,
        ContractDigest(-1305716095855699233)
    );
}

#[test]
fn the_meta_socket_greets_with_the_meta_contracts_digest() {
    assert_eq!(
        meta::Input::greeting().contract_digest,
        ContractDigest(5648657340005355777)
    );
}
