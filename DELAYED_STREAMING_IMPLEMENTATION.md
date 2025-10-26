# Delayed Streaming Implementation Summary

This document summarizes the implementation of delayed streaming support in the mocktail crate.

## Overview

The implementation adds support for specifying delays between response chunks in streaming responses. This is useful for simulating:
- Slow network conditions
- Rate-limited APIs
- Progressive data loading
- Testing timeout handling

## Key Components

### 1. `BodyAction` Enum (`mocktail/src/body.rs`)

A new public enum that represents either data or a delay:

```rust
pub enum BodyAction {
    Bytes(Bytes),
    Delay(Duration),
}
```

**Key Features:**
- Derives `Debug`, `Clone`, `PartialEq`, `Eq`, `PartialOrd`, `Ord`
- Provides `From<Bytes>` and `From<Duration>` implementations
- Exported in the prelude for easy access

### 2. `BufList` Updates (`mocktail/src/body/buf_list.rs`)

The internal `BufList` structure now stores `BodyAction` instead of `Bytes`:

**Changes:**
- Internal storage: `VecDeque<BodyAction>` instead of `VecDeque<Bytes>`
- `Buf` trait implementation updated to skip delays when:
  - Calculating remaining bytes
  - Getting chunks
  - Advancing through the buffer
  - Building vectored I/O slices
- Added `FromIterator<BodyAction>` while keeping `FromIterator<Bytes>` for backward compatibility
- Updated `IntoIterator` to yield `BodyAction`

### 3. `Body` Structure Updates (`mocktail/src/body.rs`)

The `Body` struct now tracks async delay state:

```rust
pub struct Body {
    bufs: BufList,
    delay: Option<Pin<Box<tokio::time::Sleep>>>,
}
```

**New Methods:**
- `bytes_stream_with_delays(actions: impl IntoIterator<Item = BodyAction>) -> Self`
- `json_lines_stream_with_delays(actions: impl IntoIterator<Item = BodyAction>) -> Self`
- `pb_stream_with_delays(actions: impl IntoIterator<Item = BodyAction>) -> Self`

**Updated Implementations:**
- Custom `Default`, `Clone`, `PartialEq` implementations (delay field is ignored in comparisons)
- `poll_frame` and `poll_next` now handle delays using `tokio::time::Sleep`
- All existing constructors continue to work unchanged

### 4. Polling Logic

Both `Stream` and `http_body::Body` trait implementations now:
1. Check if there's an ongoing delay
2. Poll the delay and return `Poll::Pending` if not complete
3. When no delay is active, pop the next action
4. Return `Bytes` immediately or start a new delay as needed

### 5. Mock Builder Integration (`mocktail/src/mock_builder/then.rs`)

Added convenience methods to the `Then` builder:
- `bytes_stream_with_delays(actions: impl IntoIterator<Item = BodyAction>) -> Self`
- `json_lines_stream_with_delays(actions: impl IntoIterator<Item = BodyAction>) -> Self`
- `pb_stream_with_delays(actions: impl IntoIterator<Item = BodyAction>) -> Self`

## Usage Example

```rust
use mocktail::prelude::*;
use std::time::Duration;

let mut mocks = MockSet::new();
mocks.mock(|when, then| {
    when.get().path("/slow-api");
    then.bytes_stream_with_delays([
        BodyAction::Bytes("chunk1\n".into()),
        BodyAction::Delay(Duration::from_millis(100)),
        BodyAction::Bytes("chunk2\n".into()),
        BodyAction::Delay(Duration::from_millis(100)),
        BodyAction::Bytes("chunk3\n".into()),
    ]);
});
```

## Backward Compatibility

All changes maintain full backward compatibility:
- Existing methods (`bytes_stream`, `json_lines_stream`, `pb_stream`) work unchanged
- Existing code continues to compile and run without modifications
- The `BufList` accepts both `Bytes` and `BodyAction` through different `FromIterator` implementations

## Testing

Added comprehensive test in `mocktail-tests/tests/examples/http_streaming.rs`:
- `test_bytes_stream_with_delays()` - Verifies delays occur between chunks with timing assertions

## Documentation

- Updated README.md with feature description and usage example
- Added example file: `mocktail/examples/delayed_streaming.rs`
- Exported `BodyAction` in prelude for easy access
- Added inline documentation for all new methods

## Files Modified

1. `mocktail/src/body.rs` - Added `BodyAction`, updated `Body` struct
2. `mocktail/src/body/buf_list.rs` - Updated to store `BodyAction`
3. `mocktail/src/lib.rs` - Exported `BodyAction` in prelude
4. `mocktail/src/mock_builder/then.rs` - Added delay-aware builder methods
5. `mocktail/README.md` - Updated features and examples
6. `mocktail/Cargo.toml` - Added dev-dependencies for examples
7. `mocktail-tests/tests/examples/http_streaming.rs` - Added test

## Files Created

1. `mocktail/examples/delayed_streaming.rs` - Standalone example demonstrating the feature
2. `DELAYED_STREAMING_IMPLEMENTATION.md` - This document

