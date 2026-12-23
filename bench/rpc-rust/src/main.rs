//! What a protocol's messages cost in Rust: the notifications of `bench/decode/stream.json`, ACP's
//! `session/update` as an agent streams a turn, each read three ways from the same text: by
//! serde_json into a `Value`, which knows no type; by ACP's own Rust types; and by the module
//! flowapi prints for ACP's schema. The params alone first, then the whole JSON-RPC message, which
//! flowapi's peer reads and ACP's types are read out of as their crate's users do: the envelope
//! first, `params` left as text until the method is known. Then a request and its answer through
//! two peers. Every message is first checked to come back as it was sent. The best of 7 rounds
//! after a warm-up, a message, over the whole stream. Writes `bench/results/rpc-rust.md` and
//! `rpc-rust.json`, which `check` holds to the budget.

#[rustfmt::skip]
#[path = "../../../crates/flowapi-rpc-rust/tests/out/acp/mod.rs"]
mod acp;

use acp::{Agent, Client, Event, Failure, Peer, agent, types};
use agent_client_protocol_schema::v2 as official;
use serde::Deserialize;
use serde_json::value::RawValue;
use serde_json::{Value, json};
use std::fmt::Write as _;
use std::hint::black_box;
use std::time::Instant;

const PASSES: usize = 3_000;
const ROUNDS: usize = 7;

/// The best round's nanoseconds a message, of `PASSES` passes over the texts.
fn time<R>(texts: &[String], mut read: impl FnMut(&str) -> R) -> f64 {
    let mut best = f64::MAX;
    for round in 0..=ROUNDS {
        let started = Instant::now();
        for _ in 0..PASSES {
            for text in texts {
                black_box(read(black_box(text)));
            }
        }
        #[expect(clippy::cast_precision_loss, reason = "a count of nanoseconds")]
        let each = started.elapsed().as_nanos() as f64 / (PASSES * texts.len()) as f64;
        if round > 0 {
            best = best.min(each);
        }
    }
    best
}

fn value(text: &str) -> Value {
    serde_json::from_str(text).expect("JSON")
}

/// A notification as it is read before its type is known.
#[derive(Deserialize)]
struct Envelope<'a> {
    #[expect(dead_code, reason = "read, as the envelope's reader reads it")]
    jsonrpc: &'a str,
    method: &'a str,
    #[serde(borrow)]
    params: &'a RawValue,
}

fn official_message(text: &str) -> official::UpdateSessionNotification {
    let envelope: Envelope<'_> = serde_json::from_str(text).expect("an envelope");
    assert_eq!(envelope.method, "session/update");
    serde_json::from_str(envelope.params.get()).expect("an update")
}

/// A request's text made, read, answered, and the answer read.
fn round_trip(
    client: &mut Peer<Client, Agent, Result<types::NewSessionResponse, Failure>>,
    agent: &mut Peer<Agent, Client, ()>,
    params: &types::NewSessionRequest,
    result: &types::NewSessionResponse,
) -> types::NewSessionResponse {
    let sent = client
        .request::<agent::SessionNew>(params, |answer| answer)
        .expect("JSON");
    let Some(Event::Request(agent::Request::SessionNew(_, reply))) =
        agent.receive(&sent.text).next()
    else {
        unreachable!("the agent is asked for a session")
    };
    let text = agent.respond(reply.result(result)).expect("an answer");
    match client.receive(&text).next() {
        Some(Event::Answer(Ok(result))) => result,
        _ => unreachable!("the client is answered"),
    }
}

fn main() {
    let stream: Vec<Value> = serde_json::from_str(
        &std::fs::read_to_string("../decode/stream.json").expect("run from bench/rpc-rust"),
    )
    .expect("the stream is JSON");
    let params: Vec<String> = stream.iter().map(Value::to_string).collect();
    let messages: Vec<String> = stream
        .iter()
        .map(|p| json!({"jsonrpc": "2.0", "method": "session/update", "params": p}).to_string())
        .collect();

    for text in &params {
        let read: types::UpdateSessionNotification = serde_json::from_str(text).expect("read");
        let back = serde_json::to_value(&read).expect("JSON");
        assert_eq!(back, value(text), "flowapi's comes back as it was");
        serde_json::from_str::<official::UpdateSessionNotification>(text).expect("read");
    }

    let as_value = time(&params, value);
    let ours = time(&params, |t| {
        serde_json::from_str::<types::UpdateSessionNotification>(t).expect("read")
    });
    let theirs = time(&params, |t| {
        serde_json::from_str::<official::UpdateSessionNotification>(t).expect("read")
    });
    let whole_value = time(&messages, value);
    let mut client: Peer<Client, Agent, ()> = Peer::new();
    let whole_ours = time(&messages, |t| client.receive(t).next());
    let whole_theirs = time(&messages, official_message);

    let mut client = Peer::new();
    let mut agent = Peer::new();
    let new: types::NewSessionRequest =
        serde_json::from_value(json!({"cwd": "/work", "mcpServers": []})).expect("a request");
    let result: types::NewSessionResponse =
        serde_json::from_value(json!({"sessionId": "sess_01"})).expect("a result");
    let trip = time(&[String::new()], |_| {
        round_trip(&mut client, &mut agent, &new, &result)
    });

    let bytes: usize = messages.iter().map(String::len).sum::<usize>() / messages.len();
    let row = |out: &mut String, name: &str, a: f64, b: f64| {
        let _ = writeln!(out, "| {name} | {a:.0} ns | {b:.0} ns |");
    };
    let mut out = format!(
        "# Reading ACP's messages in Rust\n\nWritten by `cargo run --release` in `bench/rpc-rust`; do not edit. {}\n\nThe {} messages of `bench/decode/stream.json`, ACP v2's `session/update`, {bytes} bytes each on average as whole messages. \"Params\" is the notification's params read from their text; \"message\" is the whole JSON-RPC message, the method told and the params read. ACP's own types are `agent-client-protocol-schema` 1.26.1; both are of the same schema, and both read a field it says to in spite of its value. The best of {ROUNDS} rounds of {PASSES} passes over the stream, after a warm-up.\n\n| Read by | params | message |\n| --- | ---: | ---: |\n",
        machine(),
        messages.len(),
    );
    row(&mut out, "flowapi's module", ours, whole_ours);
    row(&mut out, "ACP's own Rust types", theirs, whole_theirs);
    row(
        &mut out,
        "serde_json, into a `Value`",
        as_value,
        whole_value,
    );
    let _ = write!(
        out,
        "\nA request made, read by the other side, answered and the answer read (`session/new`): {trip:.0} ns, both peers' work together.\n"
    );
    std::fs::write("../results/rpc-rust.md", &out).expect("the results are writable");
    let json = json!({
        "ns": {
            "params": {"flowapi": ours, "official": theirs, "value": as_value},
            "message": {"flowapi": whole_ours, "official": whole_theirs, "value": whole_value},
            "roundTrip": trip,
        },
    });
    let json = serde_json::to_string_pretty(&json).expect("JSON");
    std::fs::write("../results/rpc-rust.json", json + "\n").expect("the results are writable");
    println!("{out}");
}

/// The day and the machine, for the results.
fn machine() -> String {
    let run = |program: &str, args: &[&str]| {
        std::process::Command::new(program)
            .args(args)
            .output()
            .ok()
            .and_then(|o| String::from_utf8(o.stdout).ok())
            .map(|s| s.trim().to_owned())
            .filter(|s| !s.is_empty())
            .unwrap_or_else(|| String::from("unknown"))
    };
    format!(
        "{}, {}, {}.",
        run("date", &["+%Y-%m-%d"]),
        run("sysctl", &["-n", "machdep.cpu.brand_string"]),
        run("rustc", &["--version"])
    )
}
