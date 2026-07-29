use std::{fmt::Debug, future::Future};

use commonware_codec::{EncodeSize, Read, Write};
use nunchi_common::{RuntimeContext, StateStore};

/// Consensus-side payload carried by blocks but driven outside ordinary runtime transactions.
pub trait BlockExtension: 'static {
    /// Extension payload embedded in a proposed block.
    type Payload: Clone
        + Debug
        + EncodeSize
        + Read<Cfg = Self::ReadCfg>
        + Write
        + Send
        + Sync
        + 'static;

    /// Codec config used to decode the extension payload.
    type ReadCfg: Clone + Send + Sync + 'static;

    /// Payload to use for genesis blocks.
    fn genesis_payload() -> Self::Payload;
}

/// Proposal-side driver for a block extension.
///
/// Finalization/reporting is intentionally not part of this trait. Extensions that need finalized
/// block notifications should wire that through the consensus/marshal reporter path that owns
/// acknowledgements for those notifications.
///
/// # Call lifecycle
///
/// The methods on this trait are called in the following order depending on the phase:
///
/// **Proposal (leader only):**
/// 1. [`propose`](Self::propose) -- generate the payload.
/// 2. [`apply_payload`](Self::apply_payload) -- apply it to the state batch used for the proposal.
///
/// **Verify (all validators for a received block):**
/// 1. [`verify_payload`](Self::verify_payload) -- stateless/local validation.
/// 2. [`apply_payload`](Self::apply_payload) -- apply it to a temporary state batch
///    (`commit_extension = false`). State changes are discarded after verification.
///
/// **Apply (certified block, all validators):**
/// 1. [`apply_payload`](Self::apply_payload) -- apply it to the persistent state batch
///    (`commit_extension = true`).
/// 2. [`commit_payload`](Self::commit_payload) -- perform irreversible side effects.
pub trait ConsensusExtension: BlockExtension + Clone + Send + 'static {
    /// Produce the extension payload to include in the next proposed block.
    ///
    /// Called only when this node is the elected block leader, before the block is sent
    /// to other validators. The returned payload is embedded in the block and will be
    /// passed to [`verify_payload`](Self::verify_payload) on receiving validators.
    ///
    /// Side effects should be deferred until [`commit_payload`](Self::commit_payload)
    /// because the proposal may not reach consensus.
    fn propose(&mut self) -> impl Future<Output = Self::Payload> + Send;

    /// Verify an extension payload received in a proposed block.
    ///
    /// Called during the **verify** phase, before
    /// [`apply_payload`](Self::apply_payload). Returning `false` causes the
    /// block to be rejected (the verify path returns `None` immediately).
    ///
    /// This is treated as a **consensus rule**: all honest validators must
    /// agree on the result for the same payload, otherwise the network will
    /// diverge. Implementations must not mutate any persistent state because
    /// this method may be called for blocks that are ultimately not applied.
    fn verify_payload(&mut self, _payload: &Self::Payload) -> impl Future<Output = bool> + Send {
        std::future::ready(true)
    }

    /// Apply the extension payload to the same authenticated state store used by
    /// runtime transactions.
    ///
    /// Called in **both** the verify phase and the apply phase:
    ///
    /// - **Verify:** `commit_extension` is `false`. State changes are written to a
    ///   temporary batch that is discarded after verification.
    /// - **Apply (certified block):** `commit_extension` is `true`. State changes are
    ///   committed and [`commit_payload`](Self::commit_payload) is called afterwards.
    ///
    /// Returning `false` causes the block to be rejected:
    /// [`discard_block`](crate::EventConsumer::discard_block) is called on the event
    /// consumer and the execution path returns `None`.
    ///
    /// Because this method runs during verify (where the state batch is later
    /// discarded) **and** again during apply, implementations must be idempotent
    /// with respect to the provided state store.
    fn apply_payload<S>(
        &mut self,
        _state: &mut S,
        _context: RuntimeContext,
        _payload: &Self::Payload,
    ) -> impl Future<Output = bool> + Send
    where
        S: StateStore + Send + Sync,
    {
        std::future::ready(true)
    }

    /// Perform irreversible side effects for a certified block's extension payload.
    ///
    /// Called **only** during the apply phase, after
    /// [`apply_payload`](Self::apply_payload) has returned `true`. Unlike
    /// `apply_payload`, this method is never called during the verify phase, so
    /// it executes exactly once per committed block.
    ///
    /// Use this for side effects that should only happen when a block is
    /// definitively committed (e.g., triggering a DKG round, emitting
    /// notifications).
    ///
    /// This method cannot fail (it returns `()`). Any errors should be
    /// handled internally or cause a panic if they represent unrecoverable
    /// state corruption.
    fn commit_payload<S>(
        &mut self,
        _state: &mut S,
        _context: RuntimeContext,
        _payload: &Self::Payload,
    ) -> impl Future<Output = ()> + Send
    where
        S: StateStore + Send + Sync,
    {
        std::future::ready(())
    }
}

/// Pair of extra consensus extensions carried in one block extension slot.
#[derive(Clone, Copy, Debug, Default)]
pub struct Composite<A, B>(pub A, pub B);

impl<A, B> Composite<A, B> {
    pub const fn new(left: A, right: B) -> Self {
        Self(left, right)
    }
}

impl<A, B> BlockExtension for Composite<A, B>
where
    A: BlockExtension,
    B: BlockExtension,
{
    type Payload = (A::Payload, B::Payload);
    type ReadCfg = (A::ReadCfg, B::ReadCfg);

    fn genesis_payload() -> Self::Payload {
        (A::genesis_payload(), B::genesis_payload())
    }
}

impl<A, B> ConsensusExtension for Composite<A, B>
where
    A: ConsensusExtension,
    B: ConsensusExtension,
{
    async fn propose(&mut self) -> Self::Payload {
        let left = self.0.propose().await;
        let right = self.1.propose().await;
        (left, right)
    }

    async fn verify_payload(&mut self, payload: &Self::Payload) -> bool {
        self.0.verify_payload(&payload.0).await && self.1.verify_payload(&payload.1).await
    }

    async fn apply_payload<S>(
        &mut self,
        state: &mut S,
        context: RuntimeContext,
        payload: &Self::Payload,
    ) -> bool
    where
        S: StateStore + Send + Sync,
    {
        self.0.apply_payload(state, context, &payload.0).await
            && self.1.apply_payload(state, context, &payload.1).await
    }

    async fn commit_payload<S>(
        &mut self,
        state: &mut S,
        context: RuntimeContext,
        payload: &Self::Payload,
    ) where
        S: StateStore + Send + Sync,
    {
        self.0.commit_payload(state, context, &payload.0).await;
        self.1.commit_payload(state, context, &payload.1).await;
    }
}

/// Empty extra consensus extension for chains without additional non-DKG payloads.
#[derive(Clone, Copy, Debug, Default)]
pub struct NoConsensusExtension;

impl BlockExtension for NoConsensusExtension {
    type Payload = ();
    type ReadCfg = ();

    fn genesis_payload() -> Self::Payload {}
}

impl ConsensusExtension for NoConsensusExtension {
    fn propose(&mut self) -> impl Future<Output = Self::Payload> + Send {
        std::future::ready(())
    }
}
