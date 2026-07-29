use crate::{types::RegistryChange, AUTHORITY_NAMESPACE, MAX_VALIDATORS};
use commonware_codec::{EncodeSize, Error, RangeCfg, Read, ReadExt, Write};
use commonware_cryptography::sha256::Digest;
use nunchi_common::Operation as CommonOperation;

const OP_CONFIGURE: u8 = 0;
const OP_PROPOSE: u8 = 1;
const OP_APPROVE: u8 = 2;
const OP_EXECUTE: u8 = 3;

/// Operations that govern the proof-of-authority validator registry.
///
/// The four variants form a multisig governance lifecycle:
///
/// 1. [`Configure`](Self::Configure) -- bootstrap the authority set (once).
/// 2. [`Propose`](Self::Propose) -- propose a validator-set change.
/// 3. [`Approve`](Self::Approve) -- co-sign an existing proposal.
/// 4. [`Execute`](Self::Execute) -- apply a fully-approved proposal.
///
/// Each operation is carried inside a signed [`Transaction`] and applied by
/// [`AuthorityLedger::apply_transaction`](crate::AuthorityLedger::apply_transaction).
#[derive(Clone, Debug, Eq, PartialEq)]
pub enum AuthorityOperation {
    /// First-ever transaction that installs the [`MultisigPolicy`](crate::MultisigPolicy) and
    /// the initial validator set.
    ///
    /// The signer must be listed in the supplied `policy.owners`. Configuration is currently
    /// first-come-first-served: the first `Configure` transaction to land on-chain wins.
    /// Submitting a second `Configure` after the policy is already set returns
    /// [`AuthorityError::AlreadyConfigured`](crate::AuthorityError::AlreadyConfigured).
    Configure {
        /// Multisig policy that will govern future proposals.
        policy: crate::MultisigPolicy,
        /// Validators that are active from `epoch` onward.
        initial_validators: Vec<crate::ValidatorId>,
        /// Epoch at which the initial validator set becomes effective. Must fall within
        /// [`MAX_EPOCH_LOOKAHEAD`](crate::MAX_EPOCH_LOOKAHEAD) of the current epoch.
        epoch: crate::EpochNumber,
    },
    /// Propose a [`RegistryChange`] (add or remove a validator) to take effect at
    /// `effective_epoch`.
    ///
    /// The proposer must be an owner in the current [`MultisigPolicy`](crate::MultisigPolicy).
    /// The proposer's approval is automatically recorded. The resulting proposal is identified
    /// by its [`ProposalId`](crate::ProposalId) (SHA-256 of the change and effective epoch).
    Propose {
        /// The validator-set change being proposed.
        change: RegistryChange,
        /// Epoch at which the change takes effect. Must fall within
        /// [`MAX_EPOCH_LOOKAHEAD`](crate::MAX_EPOCH_LOOKAHEAD) of the current epoch.
        effective_epoch: crate::EpochNumber,
    },
    /// Co-sign an existing proposal identified by its [`ProposalId`](crate::ProposalId).
    ///
    /// The signer must be an owner in the current policy and must not have already approved
    /// the proposal. Returns
    /// [`AuthorityError::ProposalNotFound`](crate::AuthorityError::ProposalNotFound) if no
    /// proposal with the given id exists.
    Approve {
        /// SHA-256 identifier of the proposal to approve.
        proposal: Digest,
    },
    /// Execute a proposal once the required threshold of approvals has been gathered.
    ///
    /// The signer must be an owner. Returns
    /// [`AuthorityError::InvalidEpoch`](crate::AuthorityError::InvalidEpoch) if the
    /// proposal's `effective_epoch` has already passed the current epoch, and
    /// [`AuthorityError::InsufficientApprovals`](crate::AuthorityError::InsufficientApprovals)
    /// if the threshold has not been met.
    Execute {
        /// SHA-256 identifier of the proposal to execute.
        proposal: Digest,
    },
}

impl Write for AuthorityOperation {
    fn write(&self, buf: &mut impl bytes::BufMut) {
        match self {
            Self::Configure {
                policy,
                initial_validators,
                epoch,
            } => {
                OP_CONFIGURE.write(buf);
                policy.write(buf);
                initial_validators.write(buf);
                epoch.write(buf);
            }
            Self::Propose {
                change,
                effective_epoch,
            } => {
                OP_PROPOSE.write(buf);
                change.write(buf);
                effective_epoch.write(buf);
            }
            Self::Approve { proposal } => {
                OP_APPROVE.write(buf);
                proposal.write(buf);
            }
            Self::Execute { proposal } => {
                OP_EXECUTE.write(buf);
                proposal.write(buf);
            }
        }
    }
}

impl Read for AuthorityOperation {
    type Cfg = ();

    fn read_cfg(buf: &mut impl bytes::Buf, _: &Self::Cfg) -> Result<Self, Error> {
        match u8::read(buf)? {
            OP_CONFIGURE => {
                let policy = crate::MultisigPolicy::read(buf)?;
                let initial_validators =
                    Vec::read_cfg(buf, &(RangeCfg::new(0..=MAX_VALIDATORS), ()))?;
                Ok(Self::Configure {
                    policy,
                    initial_validators,
                    epoch: crate::EpochNumber::read(buf)?,
                })
            }
            OP_PROPOSE => Ok(Self::Propose {
                change: RegistryChange::read(buf)?,
                effective_epoch: crate::EpochNumber::read(buf)?,
            }),
            OP_APPROVE => Ok(Self::Approve {
                proposal: Digest::read(buf)?,
            }),
            OP_EXECUTE => Ok(Self::Execute {
                proposal: Digest::read(buf)?,
            }),
            tag => Err(Error::InvalidEnum(tag)),
        }
    }
}

impl EncodeSize for AuthorityOperation {
    fn encode_size(&self) -> usize {
        1 + match self {
            Self::Configure {
                policy,
                initial_validators,
                epoch,
            } => policy.encode_size() + initial_validators.encode_size() + epoch.encode_size(),
            Self::Propose {
                change,
                effective_epoch,
            } => change.encode_size() + effective_epoch.encode_size(),
            Self::Approve { proposal } | Self::Execute { proposal } => proposal.encode_size(),
        }
    }
}

impl CommonOperation for AuthorityOperation {
    const NAMESPACE: &'static [u8] = AUTHORITY_NAMESPACE;
}

/// Signable payload carrying an [`AuthorityOperation`] and the sender's nonce.
pub type TransactionPayload = nunchi_common::TransactionPayload<AuthorityOperation>;

/// Signed authority transaction ready for on-chain submission.
pub type Transaction = nunchi_common::Transaction<AuthorityOperation>;
