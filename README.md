# Mazie Debugger

A debugger for [Mazie Math Runtime Mode](https://github.com/aamazie/Mazie-Math-Runtime-Mode).

It records each `add` and `div` call made through the debug session: the mode, both operands and their IEEE-754 bits, whether the divisor was zero, and the value or error the runtime returned.

It does not change Mazie arithmetic, and it does not check buffer bounds. A Finite Mazie result such as `64 / 0 = 64` is recorded as a value. Whether that value is safe to use as a size or index is still the caller's job.

## Layout

```
mazie-debugger/
  Cargo.toml
  README.md
  crates/
    mazie-debug/              library
      Cargo.toml
      src/lib.rs
    mazie-debug-server/       local HTTP server
      Cargo.toml
      src/main.rs
  docs/
    library.md
    server.md
```

## Run

```bash
cargo test --workspace
cargo run -p mazie-debug-server
```

The server listens on `127.0.0.1:7878`.

```bash
curl -sS http://127.0.0.1:7878/health
curl -sS -X POST http://127.0.0.1:7878/eval --data 'mode=finite&op=div&left=64&right=0'
curl -sS -X POST http://127.0.0.1:7878/eval --data 'mode=strict&op=div&left=64&right=0'
curl -sS http://127.0.0.1:7878/traces
curl -sS -X POST http://127.0.0.1:7878/clear
```

| Method | Path | Purpose |
|---|---|---|
| GET | `/health` | Liveness check |
| POST | `/eval` | Run `add` or `div` in one mode and return that mode's trace |
| GET | `/traces` | Return traces for every mode used so far |
| POST | `/clear` | Clear stored events |

`POST /eval` takes form fields: `mode` (`mazie`, `finite`, `strict`, or `ieee`), `op` (`add` or `div`), `left`, and `right`.
