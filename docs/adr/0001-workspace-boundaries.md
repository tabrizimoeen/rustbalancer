# ADR 0001 · Workspace and configuration boundaries

Use separate crates for domain state, validated configuration, backend selection, transport, and the application. The immutable registry stores ordered backends and atomic per-backend counters. Parsing rejects unknown keys and validates backend identities, socket addresses, and limits before binding. TCP uses numeric IP addresses, which avoids blocking DNS and gives each configured candidate a predictable connect budget.
