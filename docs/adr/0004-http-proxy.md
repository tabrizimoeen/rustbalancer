# ADR 0004 · HTTP reverse proxy

HTTP runs through explicit `run-http` and `check-http` commands with a separate typed TOML configuration. This preserves existing layer 4 configuration and permits independent processes for the two listeners. HTTP routes match case-insensitive exact hosts before hostless routes, then the longest matching segment-boundary path prefix. Routing uses the received URI path and forwards it with its query unchanged.

Hyper detects HTTP/1.1 or cleartext HTTP/2 prior knowledge on the downstream listener. Two shared clients maintain protocol-specific upstream pools. A route selects one destination per request from its configured upstreams using Round Robin. The route supplies a shared upstream protocol for its destinations. An HTTP/1.1 upstream receives the original Host. An HTTP/2 upstream receives the configured destination as its authority. There is no HTTP request retry or failover after dispatch.

The proxy forwards body frames as they become available. One admission permit covers the lifetime of the request and response streams, or the WebSocket tunnel after upgrade. Connection admission, HTTP/2 concurrent streams, headers, upstream dial, request lifetime and shutdown drain are bounded. Client-supplied forwarding identity headers, hop-by-hop fields and Connection-nominated headers are removed. A valid HTTP/1.1 WebSocket upgrade has its handshake headers reconstructed, then Hyper-provided upgraded I/O is copied bidirectionally with an independent tunnel deadline. HTTP/2 gRPC travels as streamed frames with its status trailers.

TLS termination, application authentication, HTTP/2 extended CONNECT and protocol-aware gRPC status synthesis for proxy errors are future work. The sample binds to loopback.
