//! Distributed key generation (DKG) resharing ceremony management.
//!
//! This crate provides an [`Actor`]/[`Mailbox`] pair that orchestrates the
//! Feldman-DeSmedt DKG and resharing protocol on top of a consensus engine.
//! The actor is driven by finalized blocks (fed through [`Mailbox`]) and
//! produces [`DealerLog`] payloads when acting as a dealer. These payloads are
//! included in a block via [`ReshareBlock::reshare_log`], and the actor calls
//! back with [`Update::Success`] or [`Update::Failure`] at the end of each
//! epoch via the [`UpdateCallBack`] trait.
//!
//! # Key types
//!
//! | Type | Purpose |
//! |------|---------|
//! | [`Actor`] / [`Mailbox`] | DKG actor and its ingress handle |
//! | [`Provider`] | Epoch-scoped signing-scheme registry |
//! | [`Finalization`] / [`Notarization`] | Re-exports from `commonware_consensus` |
//! | [`DealerLog`] | Signed dealer log included in finalized blocks |
//! | [`UpdateCallBack`] | Callback trait for epoch outcomes |
//!
//! # Integration
//!
//! 1. Create an [`Actor`] with [`Actor::new`], which returns the actor and its
//!    [`Mailbox`].
//! 2. Wire the [`Mailbox`] as a [`commonware_consensus::Reporter`] so that
//!    finalized blocks are forwarded to the actor.
//! 3. On each proposed block, call [`Mailbox::act`] to obtain an optional
//!    [`DealerLog`] for inclusion.
//! 4. Register an [`UpdateCallBack`] to react to epoch success or failure.

commonware_macros::stability_scope!(ALPHA {
use commonware_consensus::{Block, Heightable};
use commonware_cryptography::{
    bls12381::{dkg::feldman_desmedt::SignedDealerLog, primitives::variant::MinSig},
    ed25519,
};

mod actor;
mod consensus;
mod egress;
mod ingress;
pub mod protector;
pub mod orchestrator;
mod setup;
mod state;
#[cfg(test)]
mod tests;

pub use actor::{Actor, Config, Execution};
pub use consensus::{
    Activity, Context, EdScheme, EpochProvider, Finalization, Identity, Notarization, Provider,
    PublicKey, Scheme, Seed, Seedable, Signature, ThresholdScheme,
};
pub use egress::{ContinueOnUpdate, PostUpdate, Update, UpdateCallBack};
pub use ingress::{Mailbox, Message};
pub use protector::{StorageKey, StorageProtector};
pub use setup::PeerConfig;
pub use state::{Epoch as StoredEpoch, Storage};

/// A signed dealer log using the [`MinSig`] BLS variant and [`ed25519`] dealer
/// identity. Each dealer produces one of these per epoch; it is included in a
/// finalized block via [`ReshareBlock::reshare_log`] so that all participants
/// can reconstruct the DKG output.
pub type DealerLog = SignedDealerLog<MinSig, ed25519::PrivateKey>;

/// Upper bound on the sharing-mode version that this build understands.
///
/// Blocks carrying a mode version higher than this value must be rejected to
/// prevent nodes from interpreting outputs produced by a future, incompatible
/// protocol version.
pub const MAX_SUPPORTED_MODE: commonware_cryptography::bls12381::primitives::sharing::ModeVersion =
    commonware_cryptography::bls12381::primitives::sharing::ModeVersion::v0();

/// Extension of [`Block`] that exposes an optional [`DealerLog`] accessor.
///
/// Implement this trait on the application block type so the DKG [`Actor`] can
/// read dealer logs from finalized blocks. Return `Some` when the block
/// contains a reshare payload and `None` otherwise.
pub trait ReshareBlock: Block + Heightable + Clone + Send + 'static {
    /// Returns the dealer log embedded in this block, if any.
    ///
    /// A block returns `Some` when the block proposer included a [`DealerLog`]
    /// produced by [`Mailbox::act`], and `None` when no reshare payload was
    /// included.
    fn reshare_log(&self) -> Option<&DealerLog>;
}
});
