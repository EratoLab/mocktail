use anyhow::Error;
use eventsource_stream::{Event, Eventsource};
use futures::{stream, Stream, StreamExt};
use mocktail::prelude::*;
use serde::{Deserialize, Serialize};
use test_log::test;
use tracing::debug;

#[derive(Debug, Clone, Serialize, Deserialize, PartialEq)]
pub struct HelloRequest {
    pub name: String,
}

#[derive(Debug, Clone, Serialize, Deserialize, PartialEq)]
pub struct HelloResponse {
    pub message: String,
}

#[test(tokio::test)]
async fn test_json_lines_stream() -> Result<(), Error> {
    let mut mocks = MockSet::new();
    mocks.mock(|when, then| {
        when.post().path("/hello").json_lines_stream([
            HelloRequest { name: "dan".into() },
            HelloRequest {
                name: "mateus".into(),
            },
        ]);
        then.json_lines_stream([
            HelloResponse {
                message: "hello dan!".into(),
            },
            HelloResponse {
                message: "hello mateus!".into(),
            },
        ]);
    });

    let server = MockServer::new_http("hello").with_mocks(mocks);
    server.start().await?;

    let client = reqwest::Client::builder().http2_prior_knowledge().build()?;

    let input_stream = json_lines_stream([
        HelloRequest { name: "dan".into() },
        HelloRequest {
            name: "mateus".into(),
        },
    ]);
    let response = client
        .post(server.url("/hello"))
        .body(reqwest::Body::wrap_stream(input_stream))
        .send()
        .await?;
    dbg!(&response);
    assert_eq!(response.status(), http::StatusCode::OK);

    let mut responses = Vec::with_capacity(2);
    let mut stream = response.bytes_stream();
    while let Some(Ok(msg)) = stream.next().await {
        debug!("recv: {msg:?}");
        responses.push(msg);
    }

    assert!(responses.len() == 2);
    dbg!(&responses);

    Ok(())
}

#[test(tokio::test)]
async fn test_bytes_stream() -> Result<(), Error> {
    let mut mocks = MockSet::new();
    mocks.mock(|when, then| {
        when.post().path("/hello").bytes_stream(["dan", "mateus"]);
        then.bytes_stream(["hello dan!", "hello mateus!"]);
    });

    let server = MockServer::new_http("hello").with_mocks(mocks);
    server.start().await?;

    let client = reqwest::Client::builder().http2_prior_knowledge().build()?;

    let chunks = ["dan", "mateus"]
        .into_iter()
        .map(Ok)
        .collect::<Vec<Result<_, std::io::Error>>>();

    let response = client
        .post(server.url("/hello"))
        .body(reqwest::Body::wrap_stream(stream::iter(chunks)))
        .send()
        .await?;
    dbg!(&response);
    assert_eq!(response.status(), http::StatusCode::OK);

    let mut responses = Vec::with_capacity(2);
    let mut stream = response.bytes_stream();
    while let Some(Ok(msg)) = stream.next().await {
        debug!("recv: {msg:?}");
        responses.push(msg);
    }

    assert!(responses.len() == 2);
    dbg!(&responses);

    Ok(())
}

#[test(tokio::test)]
async fn test_sse_stream() -> Result<(), Error> {
    let mut mocks = MockSet::new();
    mocks.mock(|when, then| {
        when.post().path("/sse-stream");
        then.bytes_stream([
            "data: msg1\n\n",
            "data: msg2\n\n",
            "data: msg3\n\n",
            "event: error\ndata: internal error\n\n",
        ]);
    });

    let server = MockServer::new_http("sse").with_mocks(mocks);
    server.start().await?;

    let client = reqwest::Client::builder().http2_prior_knowledge().build()?;

    let response = client.post(server.url("/sse-stream")).send().await?;
    assert_eq!(response.status(), http::StatusCode::OK);

    let mut events: Vec<Event> = Vec::with_capacity(4);
    let mut stream = response.bytes_stream().eventsource();
    while let Some(Ok(msg)) = stream.next().await {
        debug!("recv: {msg:?}");
        events.push(msg);
    }

    assert!(events.len() == 4);
    dbg!(&events);

    Ok(())
}

fn json_lines_stream(
    messages: impl IntoIterator<Item = impl Serialize>,
) -> impl Stream<Item = Result<Vec<u8>, std::io::Error>> {
    let chunks = messages
        .into_iter()
        .map(|msg| {
            let mut bytes = serde_json::to_vec(&msg).unwrap();
            bytes.push(b'\n');
            Ok(bytes)
        })
        .collect::<Vec<Result<_, std::io::Error>>>();
    stream::iter(chunks)
}

#[test(tokio::test)]
async fn test_bytes_stream_with_delays() -> Result<(), Error> {
    use mocktail::body::BodyAction;
    use std::time::{Duration, Instant};

    let mut mocks = MockSet::new();
    mocks.mock(|when, then| {
        when.post().path("/delayed");
        then.bytes_stream_with_delays([
            BodyAction::Bytes("chunk1".into()),
            BodyAction::Delay(Duration::from_millis(100)),
            BodyAction::Bytes("chunk2".into()),
            BodyAction::Delay(Duration::from_millis(100)),
            BodyAction::Bytes("chunk3".into()),
        ]);
    });

    let server = MockServer::new_http("delayed").with_mocks(mocks);
    server.start().await?;

    let client = reqwest::Client::builder().http2_prior_knowledge().build()?;

    let start = Instant::now();
    let response = client.post(server.url("/delayed")).send().await?;
    assert_eq!(response.status(), http::StatusCode::OK);

    let mut responses = Vec::with_capacity(3);
    let mut chunk_times = Vec::new();
    let mut stream = response.bytes_stream();

    while let Some(Ok(msg)) = stream.next().await {
        // Skip empty chunks
        if msg.is_empty() {
            debug!("skipping empty chunk");
            continue;
        }
        chunk_times.push(start.elapsed());
        debug!("recv at {:?}: {msg:?}", chunk_times.last().unwrap());
        responses.push(msg);
    }

    assert_eq!(responses.len(), 3);
    assert_eq!(responses[0], "chunk1");
    assert_eq!(responses[1], "chunk2");
    assert_eq!(responses[2], "chunk3");

    // Verify that delays occurred (with some tolerance for timing)
    // First chunk should be immediate
    assert!(chunk_times[0] < Duration::from_millis(50));
    // Second chunk should be after ~100ms
    assert!(chunk_times[1] >= Duration::from_millis(90));
    assert!(chunk_times[1] < Duration::from_millis(150));
    // Third chunk should be after ~200ms total
    assert!(chunk_times[2] >= Duration::from_millis(190));
    assert!(chunk_times[2] < Duration::from_millis(250));

    Ok(())
}
