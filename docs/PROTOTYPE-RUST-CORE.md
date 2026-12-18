# NOVA Rust Core — Prototype 0

**Status:** experimental code; not a protocol specification or production software.  
**Branch:** prototype/rust-core

## Purpose

Establish a small Rust workspace and begin expressing protocol data structures as code. The first crate is nova-core.

## Included

- Basic transaction data structure using integer amounts.
- Basic block header and block data structures.
- Structural validation for required fields and genesis/parent relationships.
- Unit tests for initial validation rules.

## Explicitly not included

- Cryptographic hashing or block identifiers.
- Digital signatures, key generation, or wallet functionality.
- Account balances, transaction execution, fees, or monetary policy.
- Peer-to-peer networking or persistent storage.
- Validator admission, staking, committee selection, or consensus.
- Production-grade serialization or security guarantees.

The parent block reference is currently an opaque string, not a verified hash. The timestamp is supplied data and is not independently validated.

## Run locally

Install Rust using the official instructions at https://rust-lang.org/learn/get-started/

From the repository root:

    cargo check --workspace
    cargo test --workspace
    cargo run -p nova-core

## Next engineering tasks

1. Run formatting, compilation, and tests locally or in CI.
2. Decide and document canonical serialization before introducing block hashing.
3. Specify transaction identity, signature scheme, and validation semantics.
4. Design state transition rules and deterministic execution.
5. Only then connect blocks into a chain and evaluate consensus alternatives.

Do not use this prototype to hold, transfer, or represent real funds.
