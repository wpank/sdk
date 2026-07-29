use std::collections::{BTreeMap, BTreeSet};

use crate::{
    engine::validate_order, ClobError, ClobOperation, MatchBatch, MatchEngine, Market, MarketId,
    Order, OrderId, Transaction, MAX_MATCH_BATCH_FILLS, MAX_MATCH_BATCH_ORDERS,
};
use commonware_codec::{Encode, Read};
use commonware_cryptography::PublicKey;
use commonware_p2p::{Receiver, Recipients, Sender};
use commonware_runtime::{Handle, Spawner};
use futures::{
    channel::{mpsc, oneshot},
    FutureExt, SinkExt, StreamExt,
};
use nunchi_common::{Address, RuntimeContext};
use tracing::{debug, warn};

/// Runtime settings for the validator-local CLOB actor.
#[derive(Clone, Debug, Eq, PartialEq)]
pub struct ClobConfig {
    /// Bounded channel capacity for the actor mailbox. Senders will apply
    /// back-pressure when the channel is full.
    pub mailbox_size: usize,
}

impl Default for ClobConfig {
    fn default() -> Self {
        Self { mailbox_size: 1024 }
    }
}

enum Message {
    SubmitOrder {
        tx: Transaction,
        responder: oneshot::Sender<Result<(), ClobError>>,
    },
    UpsertMarket {
        market: Market,
        sequence: u64,
    },
    SyncAccepted {
        market: Market,
        sequence: u64,
        accepted_orders: Vec<OrderId>,
        order_updates: Vec<(OrderId, Option<Order>)>,
        nonce_updates: Vec<(Address, u64)>,
        responder: oneshot::Sender<Result<(), ClobError>>,
    },
    SyncNonce {
        account: Address,
        nonce: u64,
        responder: oneshot::Sender<Result<(), ClobError>>,
    },
    Propose {
        responder: oneshot::Sender<MatchBatch>,
    },
}

/// Cloneable ingress handle for a running validator-local CLOB actor.
#[derive(Clone, Debug)]
pub struct ClobMailbox {
    sender: mpsc::Sender<Message>,
}

impl ClobMailbox {
    /// Submit a signed order intent to the local off-chain book.
    ///
    /// The order is validated (signature, nonce, market constraints) and, if
    /// accepted, queued for inclusion in the next proposer match batch.
    ///
    /// # Errors
    ///
    /// Returns a [`ClobError`] if validation fails or if the actor has stopped.
    pub async fn submit_order(&self, tx: Transaction) -> Result<(), ClobError> {
        let (responder, receiver) = oneshot::channel();
        let mut sender = self.sender.clone();
        if sender.send(Message::SubmitOrder { tx, responder }).await.is_err() {
            return Err(ClobError::ActorStopped);
        }
        receiver.await.unwrap_or(Err(ClobError::ActorStopped))
    }

    /// Make market metadata available to local proposer matching.
    pub fn upsert_market(&self, market: Market) {
        self.upsert_market_state(market, 0);
    }

    /// Make market metadata and the current committed sequence available locally.
    pub fn upsert_market_state(&self, market: Market, sequence: u64) {
        let mut sender = self.sender.clone();
        if sender
            .try_send(Message::UpsertMarket { market, sequence })
            .is_err()
        {
            warn!("clob mailbox unavailable; dropping market update");
        }
    }

    /// Synchronize the actor's local state after a match batch has been
    /// committed on-chain.
    ///
    /// This must be called after a block containing a [`MatchBatch`] has been
    /// finalized. It removes accepted orders from the pending queue, applies
    /// order state updates (fills, expirations), advances nonces, and updates
    /// the committed market sequence so the next proposal builds on the correct
    /// resting book.
    ///
    /// The method is idempotent with respect to ordering: calling it with the
    /// same committed data twice is safe because accepted orders are removed
    /// by id.
    ///
    /// # Parameters
    ///
    /// * `market` -- the market metadata to upsert locally.
    /// * `sequence` -- the committed sequence counter for this market.
    /// * `accepted_orders` -- order ids that were part of the committed batch.
    /// * `order_updates` -- post-commit snapshots of affected orders (`None` =
    ///   removed).
    /// * `nonce_updates` -- post-commit nonces for accounts whose orders were
    ///   included.
    pub async fn sync_accepted(
        &self,
        market: Market,
        sequence: u64,
        accepted_orders: Vec<OrderId>,
        order_updates: Vec<(OrderId, Option<Order>)>,
        nonce_updates: Vec<(Address, u64)>,
    ) -> Result<(), ClobError> {
        let (responder, receiver) = oneshot::channel();
        let mut sender = self.sender.clone();
        if sender
            .send(Message::SyncAccepted {
                market,
                sequence,
                accepted_orders,
                order_updates,
                nonce_updates,
                responder,
            })
            .await
            .is_err()
        {
            return Err(ClobError::ActorStopped);
        }
        receiver.await.unwrap_or(Err(ClobError::ActorStopped))
    }

    /// Apply the committed nonce for an account after payload rejection or
    /// external sync.
    ///
    /// This is used when a block is committed that does not contain a CLOB
    /// match batch (e.g., a `CreateMarket` transaction) but still advances
    /// an account nonce. Pending orders with stale nonces are dropped.
    pub async fn sync_nonce(&self, account: Address, nonce: u64) -> Result<(), ClobError> {
        let (responder, receiver) = oneshot::channel();
        let mut sender = self.sender.clone();
        if sender
            .send(Message::SyncNonce {
                account,
                nonce,
                responder,
            })
            .await
            .is_err()
        {
            return Err(ClobError::ActorStopped);
        }
        receiver.await.unwrap_or(Err(ClobError::ActorStopped))
    }

    /// Drain currently matchable signed orders into one proposed [`MatchBatch`].
    ///
    /// Pending orders are replayed against the current resting book snapshot
    /// using [`MatchEngine::replay_with_resting`]. Only orders whose nonces
    /// are contiguous from the last committed nonce are included.
    ///
    /// Calling `propose` multiple times without an intervening
    /// [`sync_accepted`](Self::sync_accepted) returns the same batch because
    /// the pending queue is not modified until the batch is committed.
    ///
    /// Returns an empty [`MatchBatch`] if there are no matchable orders or if
    /// replay produces no fills.
    pub async fn propose(&self) -> MatchBatch {
        let (responder, receiver) = oneshot::channel();
        let mut sender = self.sender.clone();
        if sender.send(Message::Propose { responder }).await.is_err() {
            return MatchBatch::default();
        }
        receiver.await.unwrap_or_default()
    }
}

/// Validator-local off-chain CLOB actor.
pub struct ClobActor {
    receiver: mpsc::Receiver<Message>,
    pending_orders: Vec<Transaction>,
    active_orders: BTreeMap<OrderId, Order>,
    markets: BTreeMap<MarketId, Market>,
    sequences: BTreeMap<MarketId, u64>,
    nonces: BTreeMap<Address, u64>,
}

impl ClobActor {
    /// Create a new CLOB actor and its cloneable [`ClobMailbox`] ingress handle.
    ///
    /// The actor is not yet running; call [`start`](Self::start) or
    /// [`start_p2p`](Self::start_p2p) to begin processing messages.
    pub fn new(config: ClobConfig) -> (Self, ClobMailbox) {
        let (sender, receiver) = mpsc::channel(config.mailbox_size);
        (
            Self {
                receiver,
                pending_orders: Vec::new(),
                active_orders: BTreeMap::new(),
                markets: BTreeMap::new(),
                sequences: BTreeMap::new(),
                nonces: BTreeMap::new(),
            },
            ClobMailbox { sender },
        )
    }

    /// Spawn the actor as a background task processing messages from the mailbox.
    ///
    /// The actor runs until every [`ClobMailbox`] handle is dropped and the
    /// internal channel is drained.
    pub fn start<E>(self, context: E) -> Handle<()>
    where
        E: Spawner + Send + 'static,
    {
        context.spawn(|_| self.run())
    }

    /// Spawn the actor with P2P propagation for signed order intents.
    ///
    /// Gossiped intents only enter the validator-local pending book. They do
    /// not produce fills by themselves; the selected proposer remains the sole
    /// source of match batches carried through the consensus extension.
    pub fn start_p2p<E, S, R>(self, context: E, p2p: (S, R)) -> Handle<()>
    where
        E: Spawner + Send + 'static,
        S: Sender + 'static,
        R: Receiver<PublicKey = S::PublicKey> + 'static,
    {
        context.spawn(|_| self.run_p2p(p2p))
    }

    async fn run(mut self) {
        while let Some(message) = self.receiver.next().await {
            self.handle(message);
        }
    }

    async fn run_p2p<S, R>(mut self, (mut sender, mut receiver): (S, R))
    where
        S: Sender,
        R: Receiver<PublicKey = S::PublicKey>,
    {
        loop {
            futures::select! {
                message = self.receiver.next().fuse() => {
                    let Some(message) = message else {
                        warn!("clob mailbox closed, stopping p2p actor");
                        return;
                    };
                    self.handle_with_gossip(message, &mut sender);
                },
                message = receiver.recv().fuse() => {
                    match message {
                        Ok((peer, bytes)) => self.handle_network(peer, bytes),
                        Err(error) => {
                            warn!(?error, "clob p2p receiver closed; continuing node-local");
                            self.run().await;
                            return;
                        }
                    }
                },
            }
        }
    }

    fn handle(&mut self, message: Message) {
        match message {
            Message::SubmitOrder { tx, responder } => {
                let result = self.accept_order(tx);
                let _ = responder.send(result);
            }
            Message::UpsertMarket { market, sequence } => {
                self.sequences.insert(market.id, sequence);
                self.markets.insert(market.id, market);
            }
            Message::SyncAccepted {
                market,
                sequence,
                accepted_orders,
                order_updates,
                nonce_updates,
                responder,
            } => {
                self.sync_accepted_batch(
                    market,
                    sequence,
                    accepted_orders,
                    order_updates,
                    nonce_updates,
                );
                let _ = responder.send(Ok(()));
            }
            Message::SyncNonce {
                account,
                nonce,
                responder,
            } => {
                self.sync_nonce_state(account, nonce);
                let _ = responder.send(Ok(()));
            }
            Message::Propose { responder } => {
                let _ = responder.send(self.propose_batch());
            }
        }
    }

    fn handle_with_gossip<S>(&mut self, message: Message, sender: &mut S)
    where
        S: Sender,
    {
        match message {
            Message::SubmitOrder { tx, responder } => {
                let gossip = tx.clone();
                let result = self.accept_order(tx);
                if result.is_ok() {
                    let sent = sender.send(Recipients::All, gossip.encode(), false);
                    if sent.is_empty() {
                        debug!("clob p2p broadcast accepted by no peers");
                    }
                }
                let _ = responder.send(result);
            }
            message => self.handle(message),
        }
    }

    fn handle_network<P>(&mut self, peer: P, mut bytes: commonware_runtime::IoBuf)
    where
        P: PublicKey,
    {
        match Transaction::read_cfg(&mut bytes, &()) {
            Ok(tx) => match self.accept_order(tx) {
                Ok(()) => debug!(?peer, "admitted gossiped clob order intent"),
                Err(error) => debug!(?peer, ?error, "rejected gossiped clob order intent"),
            },
            Err(error) => warn!(?peer, ?error, "invalid gossiped clob order intent"),
        }
    }

    fn propose_batch(&mut self) -> MatchBatch {
        if self.pending_orders.is_empty() {
            return MatchBatch::default();
        }
        let orders = self.proposal_orders();
        if orders.is_empty() {
            return MatchBatch::default();
        }
        if orders.len() > MAX_MATCH_BATCH_ORDERS {
            warn!(
                orders = orders.len(),
                "local clob proposal exceeds match batch order limits"
            );
            return MatchBatch::default();
        }
        let resting_snapshots = self
            .active_orders
            .values()
            .cloned()
            .collect::<Vec<_>>();
        let replay = MatchEngine::replay_with_resting(
            &resting_snapshots,
            &orders,
            &self.markets,
            self.sequences.clone(),
            RuntimeContext::default(),
        );
        match replay {
            Ok(result) if result.fills.is_empty() => {
                self.drop_closed_pending_orders(&result.orders);
                MatchBatch::default()
            }
            Ok(result) => {
                if result.fills.len() > MAX_MATCH_BATCH_FILLS {
                    warn!(
                        fills = result.fills.len(),
                        "local clob proposal exceeds match batch fill limits"
                    );
                    return MatchBatch::default();
                }
                MatchBatch { orders, fills: result.fills }
            }
            Err(error) => {
                warn!(?error, "dropping invalid local clob proposal batch");
                MatchBatch::default()
            }
        }
    }

    fn sync_accepted_batch(
        &mut self,
        market: Market,
        sequence: u64,
        accepted_orders: Vec<OrderId>,
        order_updates: Vec<(OrderId, Option<Order>)>,
        nonce_updates: Vec<(Address, u64)>,
    ) {
        self.sequences.insert(market.id, sequence);
        self.markets.insert(market.id, market);

        let accepted = accepted_orders.into_iter().collect::<BTreeSet<_>>();
        self.pending_orders
            .retain(|tx| !accepted.contains(&OrderId(tx.digest())));

        for (order_id, update) in order_updates {
            match update {
                Some(order) if order.status.is_open() && order.remaining_base > 0 => {
                    self.active_orders.insert(order_id, order);
                }
                _ => {
                    self.active_orders.remove(&order_id);
                }
            }
        }
        for (account, nonce) in nonce_updates {
            self.nonces.insert(account, nonce);
        }
        self.drop_stale_pending_orders();
    }

    fn drop_closed_pending_orders(&mut self, order_updates: &BTreeMap<OrderId, Order>) {
        let closed = order_updates
            .iter()
            .filter_map(|(order_id, order)| {
                if order.status.is_open() && order.remaining_base > 0 {
                    None
                } else {
                    Some(*order_id)
                }
            })
            .collect::<BTreeSet<_>>();
        self.pending_orders
            .retain(|tx| !closed.contains(&OrderId(tx.digest())));
    }

    fn accept_order(&mut self, tx: Transaction) -> Result<(), ClobError> {
        tx.verify()?;
        let ClobOperation::PlaceOrder {
            market,
            price,
            base_quantity,
            ..
        } = &tx.payload.operation
        else {
            return Err(ClobError::InvalidOrder(
                "clob actor only accepts place-order intents",
            ));
        };
        if let Some(market_info) = self.markets.get(market) {
            validate_order(market_info, *price, *base_quantity)?;
        }
        let expected = self.expected_nonce_for_account(&tx.account_id);
        if tx.payload.nonce != expected {
            return Err(ClobError::NonceMismatch {
                account: Box::new(tx.account_id),
                expected,
                actual: tx.payload.nonce,
            });
        }
        let order_id = OrderId(tx.digest());
        if self
            .pending_orders
            .iter()
            .any(|pending| OrderId(pending.digest()) == order_id)
        {
            return Err(ClobError::InvalidOrder("duplicate pending order id"));
        }
        self.pending_orders.push(tx);
        Ok(())
    }

    fn proposal_orders(&mut self) -> Vec<Transaction> {
        let mut expected_nonces = self.nonces.clone();
        let mut stale = BTreeSet::new();
        let mut orders = Vec::new();
        for tx in &self.pending_orders {
            let order_id = OrderId(tx.digest());
            let expected = expected_nonces.entry(tx.account_id.clone()).or_default();
            match tx.payload.nonce.cmp(expected) {
                std::cmp::Ordering::Less => {
                    stale.insert(order_id);
                }
                std::cmp::Ordering::Equal if self.can_locally_replay(tx) => {
                    orders.push(tx.clone());
                    if let Some(next) = expected.checked_add(1) {
                        *expected = next;
                    }
                }
                std::cmp::Ordering::Equal | std::cmp::Ordering::Greater => {}
            }
        }
        self.pending_orders
            .retain(|tx| !stale.contains(&OrderId(tx.digest())));
        orders
    }

    fn expected_nonce_for_account(&self, account: &Address) -> u64 {
        let mut expected = *self.nonces.get(account).unwrap_or(&0);
        for tx in &self.pending_orders {
            if &tx.account_id == account && tx.payload.nonce == expected {
                let Some(next) = expected.checked_add(1) else {
                    break;
                };
                expected = next;
            }
        }
        expected
    }

    fn can_locally_replay(&self, tx: &Transaction) -> bool {
        match &tx.payload.operation {
            ClobOperation::PlaceOrder { market, .. } => self.markets.contains_key(market),
            _ => false,
        }
    }

    fn sync_nonce_state(&mut self, account: Address, nonce: u64) {
        self.nonces.insert(account, nonce);
        self.drop_stale_pending_orders();
    }

    fn drop_stale_pending_orders(&mut self) {
        self.pending_orders.retain(|tx| {
            self.nonces
                .get(&tx.account_id)
                .is_none_or(|expected| tx.payload.nonce >= *expected)
        });
    }
}
