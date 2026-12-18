# Snapshot Read Theorem

## Status

This document states the snapshot theorem and the lemmas needed to prove it.
The snapshot theorem is **not proved**. Verus checked the two terminal-entry
lemmas described below. They apply to the abstract model, not to the Rust
implementation.

The ASD-STE100 skill was not available. This document uses simple English, but
it does not claim ASD-STE100 compliance.

## Terms

- An **update** is a put or a delete for one user key.
- Each committed update has a unique, increasing sequence number.
- A **snapshot** has a sequence number `s`. It can see an update only when the
  update sequence is at most `s`.
- Two keys are **equivalent** when the database comparator reports equality.
- `History` is the ordered sequence of committed updates, not the current
  physical records. Compaction can remove physical records.
- `Read(s, k)` is the result of a successful read of key `k` at a valid,
  live snapshot `s`. It is either `Some(value)` or `None`.

## Claim

For a valid database and a valid, live snapshot `s`, select the updates in
`History` that have keys equivalent to `k` and sequence numbers at most `s`.

1. If this set is empty, `Read(s, k)` is `None`.
2. Otherwise, select the update with the largest sequence number.
3. If that update is `Put(v)`, `Read(s, k)` is `Some(v)`.
4. If that update is `Delete`, `Read(s, k)` is `None`.

Updates with sequence numbers greater than `s` do not change this result.
Errors are not successful reads and must not be reported as `None`.

## Conditions

- The snapshot belongs to the database and has not been released.
- The comparator defines a stable total order and the same key equivalence
  throughout the database lifetime.
- Committed sequence numbers are unique, increase in update order, and fit in
  the 56-bit internal-key encoding.
- The initial database and each successful operation satisfy the representation
  invariant. Compaction and recovery preserve the view of every live snapshot.
- The storage environment meets its specified I/O and durability contracts.

These are proof obligations or environmental assumptions, not facts already
established by the starter model. The theorem does not specify the state after
a failed write, a crash, or a read error.

## Lemmas required

1. **Batch order:** Applying an ordered batch gives each key the result of its
   last equivalent-key operation. A delete is distinct from an absent entry.
2. **Sequence encoding:** The internal-key tag encodes and decodes each valid
   sequence and operation type without loss.
3. **Seek ordering:** For one comparator-equivalent key, an internal-key seek
   at `s` selects the largest stored sequence at most `s`, if one exists.
4. **Memtable lookup:** The memtable returns the value or deletion marker selected
   by that seek, and reports absence only when no eligible entry exists.
5. **Source selection:** Combining memtable, immutable memtable, and table
   results selects the newest eligible update. A deletion marker stops the search.
6. **Representation preservation:** A successful write, recovery, and compaction
   preserve the relation between `History` and physical records for all live
   snapshots. A tombstone may be removed only when the relation still holds.
7. **Error separation:** A storage or corruption error is returned as an error,
   not as a successful missing-key result.

## Proved terminal-entry lemmas

[`verification/write_batch_lww.rs`](./verification/write_batch_lww.rs) uses
exact byte equality, not arbitrary comparator equivalence. Its map stores
`Some(v)` for a put and `None` for a delete; absence from the map is separate.

Let `ops` be a nonempty sequence, `last` its final entry, `state` any initial
map, and `k` a key. The verified lemmas state:

1. If `last.key == k`, then applying all entries in order produces a map that
   contains `k` and maps it to `last.value`.
2. If `last.key == k` and `last.sequence <= s`, then applying only entries at
   or before `s` produces a map that contains `k` and maps it to `last.value`.

The claims cover both a put and a delete. They do not need an assumption about
the order of sequence numbers because they only concern the final entry.
They do not cover an earlier last update for a key. They do not prove that
sequence order is valid or that the Rust database implements this model.

Verus `release/0.2026.12.13.c2ee748`, with Rust `1.100.1`, reported
`4 verified, 0 errors` for the starter file. The next step is to prove the
general batch lemma, then refine the actual Rust implementation.

See [`VERUS_PROOF_PROPOSAL.md`](./VERUS_PROOF_PROPOSAL.md) for the wider plan
and [`BUG_REPORT.md`](./BUG_REPORT.md) for review findings.
