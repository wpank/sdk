<p align="center">
  <img src="image.png" alt="Nunchi" width="240" />
</p>

<h3 align="center">Nunchi SDK</h3>

<p align="center">
  modular blockchain framework adding financial primitives to commonware-based chains
</p>

<p align="center">
  <a href="https://docs.nunchi.trade"><strong>Docs</strong></a> &nbsp;&bull;&nbsp;
  <a href="https://discord.gg/nunchi"><strong>Discord</strong></a> &nbsp;&bull;&nbsp;
  <a href="https://x.com/nunchi"><strong>X</strong></a>
</p>

<p align="center">
  <a href="https://app.codecov.io/gh/nunchi-labs/sdk">
    <img src="https://codecov.io/gh/nunchi-labs/sdk/graph/badge.svg" alt="Codecov" />
  </a>
</p>

---


# What this is
The Nunchi SDK is an easy-to-use modular blockchain framework offering financial primitives for commonware-based chains. The core of the framework can be found in the [`nunchi-coins`](coins/) crate

A chain built with the Nunchi SDK adopts our coin and account model, dkg resharing, and bridging setup. The SDK is handcrafted for the requirements of specialized low-latency finance.

## Architecture

The SDK is organized in layers. Lower layers are foundational and used by
everything above them. Optional extension crates can be added to a chain
independently. The diagram below shows only the Nunchi SDK dependency edges
(commonware crates omitted for clarity).

```
                      ┌───────────┐
                      │  nunchi   │
                      │  crypto   │
                      └─────┬─────┘
                            │
                      ┌─────▼─────┐
                      │  nunchi   │
                      │  common   │
                      └──┬──┬──┬──┘
                         │  │  │
            ┌────────────┘  │  └────────────┐
            │               │               │
      ┌─────▼─────┐  ┌─────▼─────┐  ┌──────▼─────┐
      │  nunchi   │  │  nunchi   │  │   nunchi   │
      │  coins   │  │  mempool  │  │  authority │
      └───────────┘  └─────┬─────┘  └────────────┘
                           │
              ┌────────────┤
              │            │
        ┌─────▼─────┐     │      ┌───────────┐
        │  nunchi   │     │      │  nunchi   │
        │   dkg    ◄──────┘      │   rpc    │
        └─────┬─────┘            └───────────┘
              │
        ┌─────▼─────┐
        │  nunchi   │
        │   chain   │
        └──┬─────┬──┘
           │     │
     ┌─────▼──┐ ┌▼────────┐
     │ nunchi │ │  nunchi  │
     │ bridge │ │   clob   │
     └────────┘ └──────────┘
```

**Foundational crates** (required by most chains):

| Crate | Purpose |
|-------|---------|
| [`nunchi-crypto`](crypto/) | Key types and signature wrappers around commonware cryptographic primitives |
| [`nunchi-common`](common/) | Addresses, state DB abstractions, and runtime context |
| [`nunchi-coins`](coins/) | Account model, ledger, token definitions, and fee policy |

**Chain runtime** (assemble a running chain):

| Crate | Purpose |
|-------|---------|
| [`nunchi-chain`](chain/) | Block types, application trait, and consensus extension interface |
| [`nunchi-mempool`](mempool/) | P2P transaction pool |
| [`nunchi-dkg`](dkg/) | DKG resharing ceremony logic and consensus engine orchestrator |
| [`nunchi-authority`](authority/) | Proof-of-authority validator set management |
| [`nunchi-rpc`](rpc/) | Modular JSON-RPC server abstractions |

**Optional extensions** (plug into a chain as needed):

| Crate | Purpose |
|-------|---------|
| [`nunchi-bridge`](bridge/) | Foreign chain finalization certificate embedding |
| [`nunchi-oracle`](oracle/) | Interval-aware on-chain data store for namespaced, arbitrary data |
| [`nunchi-clob`](clob/) | Central limit order book for spot and derivatives execution |

**Development tooling:**

| Crate | Purpose |
|-------|---------|
| [`narae`](narae/) | Local multi-node devnet runner with TUI dashboard |
| [`nunchi-mcp`](mcp/) | MCP server exposing the SDK's JSON-RPC surface as AI-readable tools |

**Example binaries** (runnable reference implementations):

| Example | Purpose |
|---------|---------|
| [`coins-chain`](examples/coins/chain) | Reference PoA chain combining the core SDK crates |
| [`coins-indexer`](examples/coins/indexer) | Off-chain HTTP indexer for coins-chain consensus data |
| [`bridge-chain`](examples/bridge-chain) | Two-chain example bridging consensus certificates |
| [`custom-module`](examples/custom-module) | Starter template for creating a custom Nunchi module |

### Getting started

**Building a new chain:** start with `nunchi-chain`, `nunchi-coins`,
`nunchi-dkg`, and `nunchi-mempool`. Add `nunchi-authority` for a PoA
validator set. See [`coins-chain`](examples/coins/chain) for a complete
working example.

**Building an application on an existing chain:** use `nunchi-coins` types and
`nunchi-rpc` to interact with a running chain over JSON-RPC.

**Creating a custom module:** use the [`custom-module`](examples/custom-module)
template. Your module will depend on `nunchi-common` and `nunchi-crypto` at
minimum.

### Planned modules (not yet implemented)

The following modules are planned but do not exist in the repository yet:

* `nunchi-chat` -- permanent on-chain public conversations
* `nunchi-factory` -- wrapper of coins for mass issuance
* `nunchi-pos` -- proof-of-stake security setup
* `nunchi-margin` -- collateralized lending against deposited assets
* `nunchi-securities` -- tokenized securities and perps contracts
* `nunchi-vaults` -- multi-asset vaults managed by authorized off-chain parties
* `nunchi-derivatives` -- price-feed-backed derivatives products
* `nunchi-stablecoin` -- stablecoin-specific coin wrapper

## Commonware compatibility

This workspace pins `commonware-*` crates to **2026.7.0**.

When upgrading nodes:

* Do not run mixed commonware versions in the same peer set (marshal coding / ZODA shards and other wire formats are not interchangeable).
* Mid-sync glue metadata from v2026.5.0 cannot resume after upgrading to v2026.7.0; clear or re-sync any node that crashed mid state-sync before the bump.
* Fresh joining nodes can enable peer QMDB state sync with `state_sync = true`. Nunchi's resolver preserves Commonware's standard wire layout while decoding variable-value operations with the chain-wide 512 KiB value bound.
