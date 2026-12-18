use vstd::prelude::*;

verus! {

/// An abstract batch entry. `None` represents a deletion marker.
/// `sequence` is the sequence assigned by `WriteBatch::insert_into_memtable`.
pub struct Operation {
    pub sequence: nat,
    pub key: Seq<u8>,
    pub value: Option<Seq<u8>>,
}

/// Models one `WriteBatch` put or delete for an exact byte key.
/// The map retains deletion markers; it does not model comparator equivalence.
pub open spec fn apply_one(
    state: Map<Seq<u8>, Option<Seq<u8>>>,
    operation: Operation,
) -> Map<Seq<u8>, Option<Seq<u8>>> {
    state.insert(operation.key, operation.value)
}

/// Models the batch entries applied in their stored order.
/// This does not model the encoded bytes or the `MemTable` representation.
pub open spec fn apply_batch(
    state: Map<Seq<u8>, Option<Seq<u8>>>,
    operations: Seq<Operation>,
) -> Map<Seq<u8>, Option<Seq<u8>>>
    decreases operations.len(),
{
    if operations.len() == 0 {
        state
    } else {
        apply_one(
            apply_batch(state, operations.subrange(0, operations.len() - 1)),
            operations[operations.len() - 1],
        )
    }
}

/// Models the effect of one entry on a snapshot at `snapshot_sequence`.
/// Entries with a later sequence do not change the snapshot state.
pub open spec fn apply_snapshot_one(
    state: Map<Seq<u8>, Option<Seq<u8>>>,
    operation: Operation,
    snapshot_sequence: nat,
) -> Map<Seq<u8>, Option<Seq<u8>>> {
    if operation.sequence <= snapshot_sequence {
        state.insert(operation.key, operation.value)
    } else {
        state
    }
}

/// Models a snapshot view of the entries applied in their stored order.
/// This model assumes the caller supplies the intended order and initial state.
pub open spec fn apply_snapshot_batch(
    state: Map<Seq<u8>, Option<Seq<u8>>>,
    operations: Seq<Operation>,
    snapshot_sequence: nat,
) -> Map<Seq<u8>, Option<Seq<u8>>>
    decreases operations.len(),
{
    if operations.len() == 0 {
        state
    } else {
        apply_snapshot_one(
            apply_snapshot_batch(
                state,
                operations.subrange(0, operations.len() - 1),
                snapshot_sequence,
            ),
            operations[operations.len() - 1],
            snapshot_sequence,
        )
    }
}

/// States the terminal-entry case of ordered batch updates.
/// This is a model lemma, not a proof of the Rust implementation.
pub proof fn final_operation_wins(
    initial: Map<Seq<u8>, Option<Seq<u8>>>,
    operations: Seq<Operation>,
    key: Seq<u8>,
)
    requires
        operations.len() > 0,
        operations[operations.len() - 1].key == key,
    ensures
        apply_batch(initial, operations).contains_key(key),
        apply_batch(initial, operations)[key] == operations[operations.len() - 1].value,
{
    reveal(apply_batch);
    reveal(apply_one);
    assert(
        apply_batch(initial, operations)
            == apply_one(
                apply_batch(initial, operations.subrange(0, operations.len() - 1)),
                operations[operations.len() - 1],
            )
    );
}

/// States the terminal visible-entry case of a snapshot view.
/// This is a model lemma, not a proof of `DB::get_at`.
pub proof fn final_visible_operation_wins(
    initial: Map<Seq<u8>, Option<Seq<u8>>>,
    operations: Seq<Operation>,
    key: Seq<u8>,
    snapshot_sequence: nat,
)
    requires
        operations.len() > 0,
        operations[operations.len() - 1].key == key,
        operations[operations.len() - 1].sequence <= snapshot_sequence,
    ensures
        apply_snapshot_batch(initial, operations, snapshot_sequence).contains_key(key),
        apply_snapshot_batch(initial, operations, snapshot_sequence)[key]
            == operations[operations.len() - 1].value,
{
    reveal(apply_snapshot_batch);
    reveal(apply_snapshot_one);
    assert(
        apply_snapshot_batch(initial, operations, snapshot_sequence)
            == apply_snapshot_one(
                apply_snapshot_batch(
                    initial,
                    operations.subrange(0, operations.len() - 1),
                    snapshot_sequence,
                ),
                operations[operations.len() - 1],
                snapshot_sequence,
            )
    );
}

}
