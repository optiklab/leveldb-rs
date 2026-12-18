# Bug Report: leveldb-rs Review Findings

These findings came from a source review against the original LevelDB public
contracts and format documentation. They have not been fixed in this change.
The crate's existing unit tests pass, but those tests do not cover the failure
cases below.

| # | Severity | Location | Finding | Impact / suggested regression |
|---|---|---|---|---|
| 1 | High | [`src/db_impl.rs`](./src/db_impl.rs), `DB::write` | The batch is inserted into the mutable memtable before its log record is successfully appended. On an append error, the method returns without advancing `last_seq`, but leaves those entries in memory with `last_seq + 1`. If a later successful write advances the sequence to that value, a read can expose an operation whose write returned an error and which is not represented by a valid committed log record. | Inject a log writer that fails on append; make a subsequent successful write; verify the failed batch never becomes visible and recovery agrees with the live DB. Consider staging/rollback or otherwise making the in-memory and log commit points consistent. |
| 2 | High | [`src/db_impl.rs`](./src/db_impl.rs), `DB::get_internal` | The SSTable/version lookup matches only `Ok(Some(...))`; an `Err` from `current.get(...)` is silently treated like `Ok(None)`. `get_at` documents that errors are returned, and the C++ `DB::Get` contract also permits reporting read errors. | Inject a table read/checksum error for a key lookup and assert `get_at` returns an error, not a successful missing-key result. Propagate the error rather than treating it as absence. |
| 3 | High | [`src/db_impl.rs`](./src/db_impl.rs), `unsafe impl Send for DB` | `DB` contains `Rc`/`RefCell`-based state and `Options` publicly exposes cloneable `Rc<Box<dyn Cmp>>` and `Rc<Box<dyn Env>>`, whose traits do not require `Send`/`Sync`. A caller can retain a cloned `Options`, move `DB` to another thread (enabled by this impl), and access the same custom comparator/environment through the retained clone on the original thread. A custom implementation with non-thread-safe interior mutability can then be used concurrently across threads, violating Rust's `Send` safety guarantee. | Add a compile/runtime soundness test with a custom non-`Sync` comparator or environment shared through cloned options. Remove the unsafe impl or redesign the ownership/trait bounds so that moving `DB` cannot create cross-thread aliases to non-thread-safe state. |
| 4 | Medium | [`src/write_batch.rs`](./src/write_batch.rs), `WriteBatch::clear` | `clear` empties the serialized vector, including its 12-byte header. Subsequent calls such as `count()` index the missing header and panic; `put`/`delete` also cannot restore the count field. This makes the public clear operation leave the batch unusable. | Call `clear`, then `count`, `put`, and `write`; require a valid empty batch followed by valid new operations. Reinitialize the header on clear. |
| 5 | Medium | [`src/log.rs`](./src/log.rs), `LogWriter::emit_record` and `LogReader::read` | The generic `Write`/`Read` interfaces are used with single `write`/`read` calls where the format requires the complete header and payload. Those traits may legally return a short count without an error. The writer can emit truncated framing; the reader can decode a partial header or accept a zero-padded partial payload. | Use short-I/O test doubles that return only a few bytes per call. Require writing all encoded bytes and reading complete headers/payloads (or deliberately handle partial records as corruption). |

The line locations above name the affected functions; see the linked source
files for current exact line numbers.

## Upstream tracking

- Finding 1: [issue 80](https://github.com/dermesser/leveldb-rs/issues/80).
- Finding 2: [issue 75](https://github.com/dermesser/leveldb-rs/issues/75) and
  [suggested fix 76](https://github.com/dermesser/leveldb-rs/pull/76). Error
  handling also needs correction at the `Version::get` boundary.
- Finding 3: [issue 78](https://github.com/dermesser/leveldb-rs/issues/78).
- Finding 4: [issue 74](https://github.com/dermesser/leveldb-rs/issues/74) and
  [suggested fix 77](https://github.com/dermesser/leveldb-rs/pull/77).
- Finding 5: [issue 79](https://github.com/dermesser/leveldb-rs/issues/79).
