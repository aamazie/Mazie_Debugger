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

## Broader memory-safety cases

The example `crates/mazie-debug/examples/memory_safety_cases.rs` widens the 8-case probe. It still does not prove memory safety. It asks whether a returned number, converted to `usize` and used as a slice length or as an index on a 64-byte buffer, is rejected first, stays in bounds, or hits Rust's bounds check and panics.

Run it from the repository root:

```bash
cargo run -p mazie-debug --example memory_safety_cases
```

The set has 42 cases. It keeps the earlier division-by-zero cases and adds ordinary finite results, the boundaries at 63, 64, and 65, fractions, negative results, non-finite inputs, overflow to infinity, and addition. Each result is tried twice: once as a slice length, and once as an index. A length of 64 is in bounds for a 64-byte buffer. An index of 64 is not.

The 0–100 score is the same kind of score as above. Lower is better. It is the percentage of the 42 cases that were accepted and then out of bounds:

```
assessment = 100 * out_of_bounds_cases / 42
```

| Mode | Length out of bounds | Length score | Index out of bounds | Index score |
|---|---|---|---|---|
| Without the check, IEEE | 15 of 42 | 35.714… | 20 of 42 | 47.619… |
| With the Strict check | 2 of 42 | 4.762… | 7 of 42 | 16.667… |
| Mazie identity | 10 of 42 | 23.810… | 17 of 42 | 40.476… |
| Finite Mazie | 4 of 42 | 9.524… | 11 of 42 | 26.190… |

Strict mode is not 0 on this broader set. It rejects division by zero and non-finite values, but it accepts a finite result that is already too large, such as `65 / 1` or `32 + 33`. The earlier score of 0 applies only to the 8 division-focused cases.

A panic on an out-of-bounds slice or index is safe Rust refusing the access. It is not evidence of memory corruption.

## Checks for each buffer

The example `crates/mazie-debug/examples/buffer_checks.rs` repeats the bounds probe on two probe buffers, 64 bytes and 256 bytes, and then checks the 256-byte score buffer used for each assessment string.

Run it from the repository root:

```bash
cargo run -p mazie-debug --example buffer_checks
```

Each probe buffer uses the 42 cases from `memory_safety_cases.rs`, plus 6 boundary cases for that buffer: one below the length, the exact length, and one above the length, each tried as ordinary division and as division by zero. That is 48 cases per probe buffer.

A length equal to the buffer size is in bounds. An index equal to the buffer size is out of bounds. Lower scores are better.

### 64-byte probe buffer

| Mode | Length out of bounds | Length score | Index out of bounds | Index score |
|---|---|---|---|---|
| Without the check, IEEE | 19 of 48 | 39.583… | 25 of 48 | 52.083… |
| With the Strict check | 3 of 48 | 6.250… | 9 of 48 | 18.750… |
| Mazie identity | 12 of 48 | 25.000… | 21 of 48 | 43.750… |
| Finite Mazie | 6 of 48 | 12.500… | 15 of 48 | 31.250… |

### 256-byte probe buffer

| Mode | Length out of bounds | Length score | Index out of bounds | Index score |
|---|---|---|---|---|
| Without the check, IEEE | 17 of 48 | 35.417… | 18 of 48 | 37.500… |
| With the Strict check | 1 of 48 | 2.083… | 2 of 48 | 4.167… |
| Mazie identity | 8 of 48 | 16.667… | 10 of 48 | 20.833… |
| Finite Mazie | 2 of 48 | 4.167… | 4 of 48 | 8.333… |

The larger buffer has fewer out-of-bounds results because more of the same numeric results fit inside it. Strict mode is still not a bounds check. It rejects division by zero and non-finite values, but it accepts a finite result that is already larger than the buffer.

### 256-byte score buffer

Each assessment is written as a decimal string. The score-buffer check passes only when that string is exactly 256 bytes, contains digits and one decimal point, and is between 0 and 100 inclusive.

On this run, all 20 score strings passed that check, and none failed.

These checks still do not prove memory safety. They show whether an accepted result would be out of bounds if a caller used it as a length or index, and whether the printed score stayed inside its 256-byte buffer.
