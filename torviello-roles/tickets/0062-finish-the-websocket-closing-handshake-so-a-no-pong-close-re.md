+++
id = "0062"
title = "Finish the WebSocket closing handshake so a no-pong close reaches the client"
status = "backlog"
priority = "P2"
owner = "engineer"
created = "2026-11-26"
updated = "2026-12-09"
requirements = ["ENG-022"]
controls = ["GOV-07"]
depends_on = []
labels = ["engine", "websocket"]
+++
## Outcome

When the engine closes a WebSocket session (for example 1001 after missed pongs), it waits a bounded time for the client's Close reply before dropping the connection, so a client with a queued pong reads the Close frame instead of a broken pipe, and the no-pong close test in tests/integration/test_websocket.rs no longer flakes.

Found 2026-11-26 during ticket 0060 Task 10: one 'cargo test --workspace --locked -j 2 --all-features' run FAILED a_client_that_never_answers_pings_is_closed_as_going_away with "expected close 1001, got Some(Err(Io(Os { code: 32, kind: BrokenPipe })))"; the next 6 runs of that binary passed. Cause (read from code, not yet proven by a test): src/api/ws/mod.rs close_with sends Close and the session returns at once, dropping the TCP connection (code from ticket 0058, cfed93e1); the client library first tries to flush the pong for a queued Ping, gets EPIPE, and reports that before it reads the Close frame.

## Acceptance

- [ ] A test that reproduces the broken pipe deterministically fails on the current code
- [ ] The close path waits for the client's Close or a bounded timeout, then drops the socket
- [ ] The no-pong close test passes in 20 consecutive --all-features workspace runs

## Log

- 2026-11-26 — created
- 2026-12-09 — Done in CI fix round (manual-review): close_with now sends Close then reads until the client's Close, its disconnect, or CLOSE_GRACE (2 s) before dropping the socket (RFC 6455 7.1.1). The no-pong test failed in CI run 48269917940 with the documented BrokenPipe; after the change it passed 20/20 consecutive runs locally, websocket 10/10 and websocket_shed pass.
