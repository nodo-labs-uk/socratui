//! Sends flashcards straight into Anki desktop through the AnkiConnect add-on,
//! which serves an HTTP API while Anki is open.

use crate::db::Card;
use crate::export::{field, tags};
use serde_json::{Value, json};
use std::time::Duration;

pub const URL: &str = "http://127.0.0.1:8765";

/// Calls one AnkiConnect action and returns its result.
fn call(url: &str, action: &str, params: Value) -> Result<Value, String> {
    let agent = ureq::AgentBuilder::new()
        .timeout_connect(Duration::from_secs(2))
        .timeout_read(Duration::from_secs(15))
        .build();
    let body: Value = agent
        .post(url)
        .send_json(json!({"action": action, "version": 6, "params": params}))
        .map_err(|e| e.to_string())?
        .into_json()
        .map_err(|e| e.to_string())?;
    match body["error"].as_str() {
        Some(error) => Err(error.to_string()),
        None => Ok(body["result"].clone()),
    }
}

/// Anki's deck names. An error means Anki is closed or has no AnkiConnect.
pub fn decks(url: &str) -> Result<Vec<String>, String> {
    let result = call(url, "deckNames", json!({}))?;
    let mut decks: Vec<String> = result
        .as_array()
        .into_iter()
        .flatten()
        .filter_map(|d| d.as_str().map(String::from))
        .collect();
    decks.sort();
    Ok(decks)
}

/// Creates the deck; a deck that already exists is left as it is.
pub fn create_deck(url: &str, deck: &str) -> Result<(), String> {
    call(url, "createDeck", json!({"deck": deck})).map(|_| ())
}

/// Adds the card as a Basic note. `Ok(false)` means the deck already has a
/// note with the same front.
pub fn add_card(url: &str, deck: &str, card: &Card) -> Result<bool, String> {
    let note = json!({
        "deckName": deck,
        "modelName": "Basic",
        "fields": {"Front": field(&card.front), "Back": field(&card.back)},
        "tags": tags(card),
        "options": {"allowDuplicate": false, "duplicateScope": "deck"},
    });
    match call(url, "addNote", json!({"note": note})) {
        Ok(_) => Ok(true),
        Err(e) if e.contains("duplicate") => Ok(false),
        Err(e) => Err(e),
    }
}

/// Starts a sync with AnkiWeb, so the cards reach Anki's other devices. Anki
/// runs it in the background.
pub fn sync(url: &str) -> Result<(), String> {
    call(url, "sync", json!({})).map(|_| ())
}

/// A stand-in for AnkiConnect, for tests: it answers each call with what
/// `answer` returns for the request, and records the requests.
#[cfg(test)]
pub fn fake_server(
    answer: impl Fn(&Value) -> Value + Send + 'static,
) -> (String, std::sync::Arc<std::sync::Mutex<Vec<Value>>>) {
    use std::io::{BufRead, BufReader, Read, Write};
    let listener = std::net::TcpListener::bind("127.0.0.1:0").unwrap();
    let url = format!("http://{}", listener.local_addr().unwrap());
    let seen = std::sync::Arc::new(std::sync::Mutex::new(Vec::new()));
    let log = seen.clone();
    std::thread::spawn(move || {
        for stream in listener.incoming() {
            let mut stream = stream.unwrap();
            let mut reader = BufReader::new(stream.try_clone().unwrap());
            let mut length = 0;
            loop {
                let mut line = String::new();
                reader.read_line(&mut line).unwrap();
                if line.trim().is_empty() {
                    break;
                }
                if let Some((name, value)) = line.split_once(':')
                    && name.eq_ignore_ascii_case("content-length")
                {
                    length = value.trim().parse().unwrap();
                }
            }
            let mut body = vec![0; length];
            reader.read_exact(&mut body).unwrap();
            let request: Value = serde_json::from_slice(&body).unwrap();
            let reply = answer(&request).to_string();
            log.lock().unwrap().push(request);
            write!(
                stream,
                "HTTP/1.1 200 OK\r\nContent-Type: application/json\r\nContent-Length: {}\r\nConnection: close\r\n\r\n{reply}",
                reply.len()
            )
            .unwrap();
        }
    });
    (url, seen)
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::srs::Sched;

    #[test]
    fn adds_notes_and_treats_duplicates_as_present() {
        let (url, seen) = fake_server(|request| match request["action"].as_str() {
            Some("deckNames") => json!({"result": ["Spanish", "Default"], "error": null}),
            Some("addNote") if request["params"]["note"]["fields"]["Front"] == "Old" => {
                json!({"result": null, "error": "cannot create note because it is a duplicate"})
            }
            Some("addNote") => json!({"result": 1, "error": null}),
            _ => json!({"result": null, "error": "unsupported action"}),
        });
        assert_eq!(decks(&url).unwrap(), ["Default", "Spanish"]);
        let mut card = Card {
            id: 1,
            topic_id: 1,
            topic_title: "Rust".into(),
            subskill: None,
            front: "a < b?".into(),
            back: "yes".into(),
            sched: Sched::default(),
        };
        assert_eq!(add_card(&url, "Rust", &card), Ok(true));
        let note = seen.lock().unwrap()[1]["params"]["note"].clone();
        assert_eq!(note["deckName"], "Rust");
        assert_eq!(note["fields"]["Front"], "a &lt; b?");
        assert_eq!(note["tags"], json!(["socratui", "rust"]));
        card.front = "Old".into();
        assert_eq!(add_card(&url, "Rust", &card), Ok(false));
        assert_eq!(
            create_deck(&url, "x"),
            Err("unsupported action".to_string())
        );
    }

    #[test]
    fn a_closed_anki_is_an_error() {
        // Nothing listens on port 9 (discard) on a test machine.
        assert!(decks("http://127.0.0.1:9").is_err());
    }
}
