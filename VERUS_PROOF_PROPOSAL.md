# LevelDB Semantics and Verus Proof Proposal

## Source material reviewed

The original LevelDB public documentation and format notes reviewed were:

- `../leveldb/doc/index.md`: public database, write-batch, synchronization, iterator, snapshot, and comparator semantics.
- `../leveldb/doc/impl.md`: log/memtable/SSTable layout, levels, compaction, recovery, and tombstone reclamation.
- `../leveldb/doc/log_format.md`: block and fragmented-record framing.
- `../leveldb/doc/table_format.md`: sorted data blocks, index/metaindex, filters, and footer.
- `../leveldb/include/leveldb/db.h`, `options.h`, and `write_batch.h`: public C++ API contract.

The Rust implementation inspected includes `src/db_impl.rs`, `src/memtable.rs`,
`src/key_types.rs`, `src/cmp.rs`, `src/write_batch.rs`, `src/db_iter.rs`,
`src/version.rs`, `src/version_set.rs`, `src/log.rs`, and `src/options.rs`.

## Proposed claims

See [Snapshot Read Theorem](./SNAPSHOT_THEOREM.md) for the selected theorem,
its assumptions, and the required lemmas.

### Recommended: snapshot read returns the newest visible update

Let `E` be the set of committed key updates represented by the active memtable,
immutable memtable, and current SSTables. Each update has a user key `k`, a
strictly increasing sequence number `n`, and either `Put(v)` or `Delete`.
For a snapshot sequence `s`, define:

```text
visible(k, s) = the update e in E with key equivalent to k and maximum sequence
                number n such that n <= s
```

The claim is:

- If `visible(k, s)` is `Put(v)`, `GetAt(s, k)` returns exactly `v`.
- If it is `Delete`, or there is no such update, `GetAt(s, k)` returns no value.
- An update with sequence greater than `s` never affects this result.

This is the most useful end-to-end correctness theorem: it captures last-write
wins, deletion tombstones, and snapshots in one statement. It directly matches
the public documentation and the code path in `DB::get_internal`,
`MemTable::get`, `LookupKey`, internal-key ordering, and `Version::get`.

Its implementation proof requires explicit assumptions/invariants: comparator
equivalence is stable, sequence numbers are unique and monotonic, local
memtable/table seeks return the newest eligible version, active write sources
are searched in recency order, and compaction preserves the represented
snapshot-visible state.

### Easier first theorem: WriteBatch last-operation-wins

For an ordered batch of puts/deletes, applying operations in order leaves the
last operation for each key as that key's batch result. This is a useful,
bounded first proof, but it does not establish snapshot visibility, table
search, persistence, or compaction correctness.

### Harder theorem: compaction preserves reads

Replacing the input files of a compaction with its output files preserves
`GetAt(s, k)` for every key and every still-live snapshot `s`. This requires
proving merge ordering, version selection, and the condition for safely
discarding deletion markers against all deeper levels.

## Verus starter proof

`verification/write_batch_lww.rs` contains a Verus model of ordered updates and
two terminal-step lemmas: one for an unrestricted batch and one that applies
only operations at or before the supplied snapshot sequence. When the batch's
final operation targets `key` and is visible at that snapshot, the resulting
map records that put or tombstone for `key`. These are not yet the generalized
lemmas for an arbitrary key whose last visible operation occurs before other
keys' operations. A delete is modeled as a present tombstone (`None` inside the
map value), distinct from a key that has never been updated.

**These are only abstract model lemmas.** They do not currently verify
`WriteBatch::insert_into_memtable`, the byte encoding, skip-map behavior, or
`DB::get_internal`. Verus `release/0.2026.12.13.c2ee748`, with Rust `1.100.1`,
checked the starter file and reported `4 verified, 0 errors`. This does not
prove the proposed snapshot theorem or the Rust implementation.

## Iterative proof plan

1. **Model and validate the batch claim.** The terminal-step lemmas have been
   checked with Verus. Prove the generalized last-operation-per-key lemma by
   induction over the batch prefix. Add model tests for repeated puts,
   put-then-delete, delete-then-put, and empty values. Align the model's
   operation ordering with the serialized batch format.
2. **Prove internal-key encoding.** Specify round-trip properties for
   `build_memtable_key`, `LookupKey`, and `parse_memtable_key`; establish that
   tags preserve the sequence and value/deletion type within the 56-bit sequence
   range.
3. **Prove comparator/seek correspondence.** Show that user-key ordering followed
   by descending sequence ordering makes seeking with snapshot `s` select the
   greatest sequence not exceeding `s`, and never a newer version.
4. **Refine the memtable.** State skip-map ordering/search invariants and prove
   `MemTable::get` implements the abstract per-key lookup, including tombstones.
5. **Refine database reads.** Prove the memtable/immutable-memtable/version
   lookup path agrees with the global `visible(k,s)` definition; account for
   source recency, table errors, and the sequence captured by snapshots.
6. **Prove persistence and compaction.** Establish log recovery's preservation
   of committed batches, then prove compaction preserves live-snapshot reads and
   only drops tombstones when no deeper level can contain the key.

Each stage should have a small executable regression/property test alongside
the Verus lemma. The final theorem is not complete until the representation
relations connect the abstract state to the actual Rust operations.

## Feature-parity assessment

The Rust crate implements the central LevelDB architecture: ordered byte keys,
put/delete/write batches, log and memtable, sorted tables, manifest/version
management, levels/compaction, recovery, filters, snapshots, iterators, and
Snappy compression. Its source and README describe the intended on-disk
compatibility. The existing Rust unit suite passed (146 tests), but that is not
an interoperability proof against the C++ implementation.

It is **not a drop-in replacement for the original C++ LevelDB API**:

| Area | Rust implementation compared with documented C++ LevelDB |
|---|---|
| Core storage | The expected LSM/log/table machinery is present. On-disk compatibility should be tested by opening and modifying the same database in both implementations. |
| API surface | Rust exposes a smaller API. The inspected public Rust surface lacks C++ operations such as `GetProperty`, `GetApproximateSizes`, `DestroyDB`, and `RepairDB`; its methods/types are not source- or ABI-compatible with the C++ API. |
| Reads/options | Snapshot-specific reads and iterators are available via `get_at` and `new_iter_at`, but the Rust surface does not expose the C++ per-read controls for checksum verification or cache filling. |
| Compression | The Rust default compressor list includes no compression and Snappy; the inspected C++ headers also expose Zstd. |
| Concurrency | The Rust `DB` methods require `&mut self` and the implementation documentation says it is not concurrent. This is weaker than the C++ contract permitting concurrent `Get`, writes, and iterator creation on one DB object. Optional async wrappers are a separate interface, not equivalent to the C++ concurrency contract. |
| Reliability evidence | The Rust README explicitly cautions against using it for data one cares about. Passing its unit tests does not remove this warning or establish crash consistency, C++ interoperability, or production suitability. |

**Replacement conclusion:** It may be a candidate for applications that need the
implemented Rust API and have independently validated their formats and
failure model. It is not currently demonstrated to be a complete, safe,
drop-in replacement for original LevelDB. Before considering it for important
data, fix/review the findings in `BUG_REPORT.md`, prove or test cross-language
read/write compatibility, and test recovery and failure scenarios.
