use vstd::prelude::*;

verus! {

#[derive(Structural, PartialEq, Eq)]
pub struct Operation {
    pub sequence: nat,
    pub key: Seq<u8>,
    pub value: Option<Seq<u8>>,
}

pub open spec fn apply_one(
    state: Map<Seq<u8>, Option<Seq<u8>>>,
    operation: Operation,
) -> Map<Seq<u8>, Option<Seq<u8>>> {
    state.insert(operation.key, operation.value)
}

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
            ),
    );
}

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
            ),
    );
}

}
