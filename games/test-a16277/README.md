# test-a16277

`test-a16277` is a placeholder test game for the Rinne engine. The name is temporary. The binary depends on `rinne`, installs the log subscriber, and logs one info line to stderr at startup.

From the workspace root:

```bash
cargo run -p test-a16277
RUST_LOG=debug cargo run -p test-a16277   # adds the debug line
```

`RUST_LOG` overrides the default `info` filter. An empty or invalid value uses `info`.

The workspace [README](../../README.md) covers the toolchain and the other checks.
