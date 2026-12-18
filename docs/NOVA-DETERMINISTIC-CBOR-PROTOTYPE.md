# NOVA Deterministic Serialization — Experimental Prototype 1

**Status:** experimental implementation for evaluation; not an approved final protocol rule.  
**Branch:** `prototype/rust-core`

## Scope

This prototype adds deterministic CBOR serialization for the current in-memory transaction and block structures. It uses the Rust `cbor2` crate's RFC 8949 core deterministic encoder.

- Transaction entry point: `nova_core::serialization::encode_transaction`
- Block entry point: `nova_core::serialization::encode_block`
- A schema version field is included in each encoded object.
- Integer amounts remain unsigned integers; values above `u64::MAX` are encoded using CBOR bignums.
- The encoder emits preferred serialization, definite-length items, and bytewise-sorted encoded map keys as required by RFC 8949 §4.2.1.

## Important limitations

This is not yet a finalized NOVA wire format.

1. The field names and schema are provisional.
2. There is no decoder or strict protocol-level rejection profile yet.
3. There are no size, depth, string-normalization, or transaction-count limits yet.
4. The prototype does not yet define unknown-field handling or schema migration.
5. The current block parent reference remains an optional string, not a verified cryptographic identifier.
6. Serialization is not hashing, signing, transaction execution, or consensus.

## Tests included

- Repeated serialization of the same transaction and block produces identical bytes.
- Changing transaction data changes the encoded bytes.
- Encoded output passes the CBOR single-item well-formedness validator.
- Amounts above the 64-bit unsigned range are accepted through CBOR bignum support.

## Local verification

From the repository root:

    cargo fmt --all -- --check
    cargo check --workspace
    cargo test --workspace

## Next evaluation

1. Run the test suite on the local Windows environment and CI.
2. Add fixed hexadecimal test vectors (golden vectors).
3. Add strict decoding and rejection tests for non-deterministic encodings.
4. Define explicit limits and text normalization rules.
5. Compare the resulting profile with a small custom binary encoding.
6. Only after review, decide whether this encoding belongs in the protocol.

Do not use this prototype to hold, transfer, or represent real funds.

## Fixed transaction golden vector

The test suite now includes a fixed hexadecimal vector for a transaction with:

- schema_version = 1
- sender = `nova1sender`
- recipient = `nova1recipient`
- amount = 100
- nonce = 7

Expected bytes:

```
a5656e6f6e63650766616d6f756e7418646673656e6465726b6e6f76613173656e64657269726563697069656e746e6e6f766131726563697069656e746e736368656d615f76657273696f6e01
```

This is a regression vector for the current experimental schema, not yet a permanent network compatibility promise.

## Fixed block golden vector

A second fixed vector now covers a genesis block with height 0, no parent, timestamp 1, and one transaction matching the transaction vector above. The unit test compares the complete encoded block byte-for-byte against a fixed hexadecimal sequence. This remains a regression vector for the experimental schema, not a final network compatibility promise.
