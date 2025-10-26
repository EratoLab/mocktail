//! Example demonstrating delayed streaming responses
//!
//! This example shows how to use the BodyAction enum to create streaming
//! responses with delays between chunks, useful for simulating slow network
//! conditions or rate-limited APIs.

use mocktail::prelude::*;
use std::time::{Duration, Instant};

#[tokio::main]
async fn main() -> Result<(), Box<dyn std::error::Error>> {
    // Create a mock that responds with chunks delayed by 100ms each
    let mut mocks = MockSet::new();
    mocks.mock(|when, then| {
        when.get().path("/slow-stream");
        then.bytes_stream_with_delays([
            BodyAction::Bytes("First chunk\n".into()),
            BodyAction::Delay(Duration::from_millis(1000)),
            BodyAction::Bytes("Second chunk after 1000ms\n".into()),
            BodyAction::Delay(Duration::from_millis(2000)),
            BodyAction::Bytes("Third chunk after 2000ms\n".into()),
            BodyAction::Delay(Duration::from_millis(3000)),
            BodyAction::Bytes("Third chunk after 3000ms\n".into()),
        ]);
    });

    // Start the mock server
    let server = MockServer::new_http("delayed-example").with_mocks(mocks);
    server.start().await?;

    // Make a request to the mock server
    let client = reqwest::Client::new();
    let start = Instant::now();

    println!("Making request to mock server...");
    let response = client.get(server.url("/slow-stream")).send().await?;

    println!("Status: {}", response.status());
    println!("\nReceiving chunks:\n");

    // Stream the response chunks
    use futures::StreamExt;
    let mut stream = response.bytes_stream();
    let mut chunk_num = 1;

    while let Some(chunk) = stream.next().await {
        let elapsed = start.elapsed();
        let chunk = chunk?;
        println!(
            "Chunk {} at {:?}: {}",
            chunk_num,
            elapsed,
            String::from_utf8_lossy(&chunk)
        );
        chunk_num += 1;
    }

    Ok(())
}
