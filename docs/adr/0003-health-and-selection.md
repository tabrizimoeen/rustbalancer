# ADR 0003 · Backend health and connection selection

The `lb-health` crate owns the circuit for each backend. Configuration opts in with a `[health]` table. Upstreams begin eligible. A periodic active probe tests TCP reachability with a deadline. An active probe and a client dial each maintain an independent consecutive failure count. An upstream that crosses either threshold enters cooldown. Circuit generations discard results from connections admitted before the circuit opened.

After cooldown, a single probe or client dial acquires the half-open trial. A success clears both failure counts. A failure or cancellation starts another cooldown. Each backend has at most one periodic probe task and one probe in flight. Probe schedules are staggered and the listener stops probes when draining starts. A short lock protects the state transition and is released before network I/O.

Balancing orders candidates on each accept. The transport checks circuit eligibility again before each dial, before forwarding any data. Smooth weighted Round Robin scores eligible primary candidates, then walks the pool once for dial fallback. The least connection strategies rank a snapshot of active and dialing sessions with rotating ties. Concurrent decisions may observe the same snapshot. Consistent Hash uses rendezvous hashing with the client address and backend name for deterministic affinity. Affinity observes the TCP peer identity, including any NAT or proxy in front of this service.

Health decisions use TCP connect outcomes. Once a stream is established, forwarding errors can originate on either side, so they do not trip the upstream circuit or replay the stream.

[ADR 0011](0011-lazy-tcp-candidate-ranking.md) keeps the accept-time ranking snapshot but defers full sorting until a fallback candidate is needed.
