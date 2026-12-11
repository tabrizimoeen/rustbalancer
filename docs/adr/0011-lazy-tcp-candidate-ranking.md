# ADR 0011: defer TCP fallback ranking

Status: accepted after issue 3 before/after measurements (2026-12-11).

Snapshot load counts (LC/WLC) or rendezvous scores at selection time, preserving
the original rotated atomic-read order for LC/WLC. Find the first candidate
with a linear scan. Allocate/sort a fallback index vector only on the second
iterator advance. Keep the snapshot immutable across connect awaits and across
repeated candidate iterators.

LC/WLC compare (active+1)/weight by u128 cross multiplication and break ties in
rotated cursor order. Rendezvous preserves the existing client/backend-name
hash and descending-score/ascending-name ordering. Health eligibility remains
checked by transport at each attempt; ranking does not skip health changes or
replay sessions. Other algorithms retain their existing rotated order.

On 64-bit targets the snapshot uses the same eight bytes per backend as the old
retained index array. Fallback adds an exact-size boxed index array of at most
256 elements and constructs temporary score/sort scratch, released before the
fallback is yielded. Boxing prevents in-place collection from retaining an
oversized score-vector capacity. Selection metadata grows by a small constant rather than embedding a
maximum-size array in every task. The common path removes full sorting and one
temporary score/index allocation; fallback cost and small-pool regressions must
be measured before accepting the change. No public ranking semantics change is
intended. Reference-order tests cover ties, weights, frozen snapshots and health
filtering across 3/32/256 backends.

The measured first-candidate mean time fell 40.3–83.8% in the nine Criterion
cases. DHAT estimates approximately one fewer allocated block per successful
connection, or two for LC/WLC at 256 backends. This justifies the lazy strategy
for the common successful first dial. Full fallback LC/WLC at 32/256 costs
20.9–44.6% more time, and rendezvous/3 full fallback costs 23.0% more. Pools
with persistently unhealthy primary candidates pay this cost repeatedly.
Rendezvous/3 also increases whole-proxy allocated bytes by about 30 bytes per
connection despite saving a block. Retain these limitations when evaluating
failure-heavy or very small pools; do not claim universal latency improvement.

The 54 native runs completed 1,304,004 responses without completed errors;
36 DHAT profiles passed. Native throughput, process CPU and p99 are descriptive
short-run measurements on a shared host, with no production-capacity claim.
See PROJECT_STATUS.md for before/after tables, binary hashes, exact settings,
raw evidence locations and validation. No timing assertion is enforced in CI.
