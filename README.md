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

## Memory safety assessment

The example `crates/mazie-debug/examples/memory_assessment.rs` compares buffer-length outcomes with and without a division-by-zero check.

Run it from the repository root:

```bash
cargo run -p mazie-debug --example memory_assessment
```

The probe uses a 64-byte buffer. For each case, it divides, then casts the result to `usize` and treats that integer as a slice length. A rejected division is recorded as `rejected`. An accepted result is `in_bounds` when the length is at most 64, and `out_of_bounds` when the length is greater than 64.

"Without the check" is IEEE mode, which does not reject division by zero. "With the Strict check" is Strict mode, which returns `DivisionByZero`. Mazie identity mode and Finite Mazie are reported separately, because they return the numerator instead of rejecting a zero divisor.

### The 0–100 system

Each assessment is a score from 0 to 100. Lower is better. The score is the percentage of the 8 probe cases where the division was accepted and the converted length was longer than the buffer:

```
assessment = 100 * out_of_bounds_cases / 8
```

A score of 0 means none of those cases produced an out-of-bounds length. A score of 100 would mean every case did. The score is written as a 256-byte decimal string, with as many decimal places as fit in that buffer. The extra decimal places are formatting. They do not mean the score was measured more precisely than the case count.

| Mode | Out-of-bounds cases | Assessment |
|---|---|---|
| Without the check, IEEE | 4 of 8 | 50.000… |
| With the Strict check | 0 of 8 | 0.000… |
| Mazie identity | 2 of 8 | 25.000… |
| Finite Mazie | 2 of 8 | 25.000… |

On this probe, Strict mode improved on IEEE by 50 points, from 50 to 0, because it rejected division by zero before the result could be used as a length. Mazie identity mode kept `64 / 0` in bounds by returning 64, but `65 / 0` and `128 / 0` were out of bounds because those numerators are larger than the buffer.

### What this testing can and cannot show

This example can show whether a mode rejects division by zero, and whether an accepted result would be an out-of-bounds slice length on the 64-byte buffer.

It does not prove memory safety, and it does not measure memory corruption. The runtime is safe Rust and does not index memory itself. In safe Rust, an out-of-bounds slice panics. An in-bounds length can still be a meaningless record count, such as treating `64 / 0 = 64` as a count of zero-byte records. Whether a returned value is safe to use as a size or index remains the caller's job.

### Where Strict mode is useful

Most servers do not already run a strict floating-point mode like this one. Ordinary floating-point division follows IEEE-754, so dividing a nonzero number by zero gives infinity, and `0 / 0` gives NaN, instead of returning an error. Integer division by zero is different: in Rust it panics, and in C it is undefined behavior. That is not a server-wide strict floating-point mode.

Strict mode is a check inside this runtime. It returns `DivisionByZero` when the divisor is zero, and it rejects NaN and infinity in the inputs or the result. On the 64-byte buffer probe, that kept it from producing an out-of-bounds length, and it scored 0.

It applies only when the program calls this library's `add` and `div` methods. It does not change a server's built-in arithmetic, and it does not check buffer bounds by itself.

Mazie identity mode is a different policy. It returns the numerator when the divisor is zero, rather than rejecting the division. That can be useful when the goal is to preserve the numerator, but on this probe it was less protective than Strict mode, because the preserved numerator can be larger than the buffer.
