//! Adds flashcards to an Anki collection with Anki's own Python library, and
//! syncs it with AnkiWeb. Socratui keeps its own copy of the collection, so
//! the Anki app does not need to run on this machine.

use crate::db::Card;
use crate::export::{field, tags};
use serde_json::{Value, json};
use std::io::Write;
use std::path::{Path, PathBuf};
use std::process::{Command, Stdio};

/// The script that talks to Anki's library. It ships inside the binary.
const HELPER: &str = include_str!("anki_helper.py");

#[derive(Clone)]
pub struct Anki {
    /// A Python with Anki's library: `anki_python` from config.json, or the
    /// one in `env`, which Socratui installs itself.
    pub python: String,
    /// Where Socratui installs Anki's library, unless `anki_python` is set.
    env: Option<PathBuf>,
    /// Holds the collection, the AnkiWeb login key and the script.
    pub dir: PathBuf,
}

impl Anki {
    pub fn new(data_dir: &Path) -> Self {
        let configured = crate::provider::read_config(&data_dir.join(crate::app::CONFIG_FILE))
            .ok()
            .and_then(|c| c["anki_python"].as_str().map(String::from));
        let env = data_dir.join("anki-python");
        Self {
            python: configured
                .clone()
                .unwrap_or_else(|| env.join("bin/python").to_string_lossy().into()),
            env: configured.is_none().then_some(env),
            dir: data_dir.join("anki"),
        }
    }

    pub fn logged_in(&self) -> bool {
        self.dir.join("auth.json").exists()
    }

    /// The AnkiWeb account, once logged in.
    pub fn email(&self) -> Option<String> {
        let saved: Value =
            serde_json::from_str(&std::fs::read_to_string(self.dir.join("auth.json")).ok()?)
                .ok()?;
        saved["email"].as_str().map(String::from)
    }

    fn has_library(&self) -> bool {
        Command::new(&self.python)
            .args(["-c", "import anki"])
            .stdout(Stdio::null())
            .stderr(Stdio::null())
            .status()
            .is_ok_and(|s| s.success())
    }

    /// Installs Anki's library into Socratui's own Python environment, once.
    /// Takes a minute. A Python set in config.json is used as it is.
    fn ensure_library(&self) -> Result<(), String> {
        if self.has_library() {
            return Ok(());
        }
        let Some(env) = &self.env else {
            return Err(format!(
                "{} cannot import Anki's library; run: {} -m pip install anki",
                self.python, self.python
            ));
        };
        let quiet = |command: &mut Command| -> Result<(), String> {
            let out = command.output().map_err(|e| e.to_string())?;
            if out.status.success() {
                Ok(())
            } else {
                let error = String::from_utf8_lossy(&out.stderr);
                Err(error.lines().last().unwrap_or("failed").to_string())
            }
        };
        let uv = Command::new("uv").arg("--version").output().is_ok();
        let made = if uv {
            quiet(
                Command::new("uv")
                    .args(["venv", "-q", "--python", "3.13"])
                    .arg(env),
            )
            .and_then(|()| {
                quiet(Command::new("uv").args([
                    "pip",
                    "install",
                    "-q",
                    "--python",
                    &self.python,
                    "anki",
                ]))
            })
        } else {
            quiet(Command::new("python3").args(["-m", "venv"]).arg(env)).and_then(|()| {
                quiet(Command::new(&self.python).args(["-m", "pip", "install", "-q", "anki"]))
            })
        };
        made.map_err(|e| format!("could not install Anki's library: {e}"))
    }

    /// Logs in to AnkiWeb and downloads the collection, installing Anki's
    /// library first if it is missing. Returns how many notes the collection has.
    pub fn login(&self, email: &str, password: &str) -> Result<u64, String> {
        self.ensure_library()?;
        let out = self.run("login", &json!({"email": email, "password": password}))?;
        Ok(out["notes"].as_u64().unwrap_or(0))
    }

    /// Whether Socratui has offered the AnkiWeb login, which it does once.
    pub fn offered(data_dir: &Path) -> bool {
        crate::provider::read_config(&data_dir.join(crate::app::CONFIG_FILE))
            .is_ok_and(|c| c["anki_offered"] == true)
    }

    pub fn set_offered(data_dir: &Path) -> anyhow::Result<()> {
        let path = data_dir.join(crate::app::CONFIG_FILE);
        let mut config = crate::provider::read_config(&path)?;
        config["anki_offered"] = true.into();
        crate::provider::write_config(&path, &config)
    }

    fn command(&self, action: &str) -> Result<Command, String> {
        std::fs::create_dir_all(&self.dir).map_err(|e| e.to_string())?;
        let script = self.dir.join("anki_helper.py");
        if std::fs::read_to_string(&script).ok().as_deref() != Some(HELPER) {
            std::fs::write(&script, HELPER).map_err(|e| e.to_string())?;
        }
        let mut command = Command::new(&self.python);
        command.arg(script).arg(&self.dir).arg(action);
        Ok(command)
    }

    /// Runs the script for `action` with `input` on stdin, and parses what it prints.
    fn run(&self, action: &str, input: &Value) -> Result<Value, String> {
        let mut child = self
            .command(action)?
            .stdin(Stdio::piped())
            .stdout(Stdio::piped())
            .stderr(Stdio::piped())
            .spawn()
            .map_err(|e| format!("could not run {}: {e}", self.python))?;
        if let Some(mut stdin) = child.stdin.take() {
            stdin
                .write_all(input.to_string().as_bytes())
                .map_err(|e| e.to_string())?;
        }
        let out = child.wait_with_output().map_err(|e| e.to_string())?;
        if !out.status.success() {
            let message = String::from_utf8_lossy(&out.stderr);
            // A traceback's last line says what went wrong.
            let last = message.lines().rev().find(|l| !l.trim().is_empty());
            return Err(last.unwrap_or("the Anki script failed").trim().to_string());
        }
        serde_json::from_slice(&out.stdout).map_err(|e| format!("the Anki script said: {e}"))
    }

    pub fn decks(&self) -> Result<Vec<String>, String> {
        let decks = self.run("decks", &Value::Null)?;
        Ok(decks
            .as_array()
            .into_iter()
            .flatten()
            .filter_map(|d| d.as_str().map(String::from))
            .collect())
    }

    /// Adds each card to its deck and syncs. For each card, `true` means it
    /// was added and `false` that the collection had a card with its front.
    pub fn add(&self, cards: &[(String, Card)]) -> Result<Vec<bool>, String> {
        let input: Vec<Value> = cards
            .iter()
            .map(|(deck, card)| {
                json!({
                    "deck": deck,
                    "front": field(&card.front),
                    "back": field(&card.back),
                    "tags": tags(card),
                })
            })
            .collect();
        let results = self.run("add", &Value::Array(input))?;
        let added: Vec<bool> = results
            .as_array()
            .into_iter()
            .flatten()
            .map(|r| r == "added")
            .collect();
        if added.len() != cards.len() {
            return Err("the Anki script did not answer for every card".into());
        }
        Ok(added)
    }
}

/// An `Anki` whose Python is a stand-in script, for tests. It logs each
/// action and the cards it is sent, has the decks Default and Spanish, and
/// treats a front of "old" as a card the collection has. Its login turns down
/// the password "wrong".
#[cfg(test)]
pub fn fake(dir: &Path, logged_in: bool) -> Anki {
    std::fs::create_dir_all(dir.join("anki")).unwrap();
    let python = dir.join("fake-python");
    std::fs::write(
        &python,
        r#"#!/usr/bin/env python3
import json, sys
if sys.argv[1] == "-c":
    sys.exit(0)
folder, action = sys.argv[2], sys.argv[3]
log = open(folder + "/log", "a")
if action == "login":
    given = json.load(sys.stdin)
    if given["password"] == "wrong":
        sys.exit("AnkiWeb did not accept the login: wrong password")
    open(folder + "/auth.json", "w").write(json.dumps({"hkey": "k", "email": given["email"]}))
    print(json.dumps({"notes": 3}))
elif action == "decks":
    print(json.dumps(["Default", "Spanish"]))
    log.write("decks\n")
elif action == "add":
    cards = json.load(sys.stdin)
    log.write("add " + json.dumps(cards) + "\n")
    print(json.dumps(["present" if c["front"] == "old" else "added" for c in cards]))
else:
    sys.exit("unknown action " + action)
"#,
    )
    .unwrap();
    use std::os::unix::fs::PermissionsExt;
    std::fs::set_permissions(&python, std::fs::Permissions::from_mode(0o755)).unwrap();
    if logged_in {
        std::fs::write(dir.join("anki/auth.json"), "{}").unwrap();
    }
    Anki {
        python: python.to_string_lossy().into(),
        env: None,
        dir: dir.join("anki"),
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::srs::Sched;

    fn card(front: &str) -> Card {
        Card {
            id: 1,
            topic_id: 1,
            topic_title: "Rust".into(),
            subskill: None,
            front: front.into(),
            back: "yes".into(),
            sched: Sched::default(),
        }
    }

    #[test]
    fn sends_cards_as_html_with_tags() {
        let dir = std::env::temp_dir().join(format!("socratui-anki-{}", std::process::id()));
        let _ = std::fs::remove_dir_all(&dir);
        let anki = fake(&dir, true);
        assert!(anki.logged_in());
        assert_eq!(anki.decks().unwrap(), ["Default", "Spanish"]);
        let cards = [
            ("Rust".to_string(), card("a < b?")),
            ("Rust".into(), card("old")),
        ];
        assert_eq!(anki.add(&cards).unwrap(), [true, false]);
        let log = std::fs::read_to_string(dir.join("anki/log")).unwrap();
        let sent: Value =
            serde_json::from_str(log.lines().last().unwrap().strip_prefix("add ").unwrap())
                .unwrap();
        assert_eq!(sent[0]["front"], "a &lt; b?");
        assert_eq!(sent[0]["tags"], json!(["socratui", "rust"]));
        // The real script is written next to the collection.
        assert_eq!(
            std::fs::read_to_string(dir.join("anki/anki_helper.py")).unwrap(),
            HELPER
        );
    }

    #[test]
    fn a_failing_script_reports_its_last_line() {
        let dir = std::env::temp_dir().join(format!("socratui-anki-fail-{}", std::process::id()));
        let _ = std::fs::remove_dir_all(&dir);
        let mut anki = fake(&dir, true);
        assert_eq!(
            anki.run("nonsense", &Value::Null),
            Err("unknown action nonsense".to_string())
        );
        anki.python = "/nonexistent/python".into();
        assert!(anki.decks().unwrap_err().starts_with("could not run"));
        // A Python set in config.json is never replaced, only reported.
        assert!(
            anki.login("a@b.c", "pw")
                .unwrap_err()
                .contains("pip install anki")
        );
    }

    #[test]
    fn logs_in_and_remembers_the_account() {
        let dir = std::env::temp_dir().join(format!("socratui-anki-login-{}", std::process::id()));
        let _ = std::fs::remove_dir_all(&dir);
        let anki = fake(&dir, false);
        assert!(!anki.logged_in());
        assert_eq!(
            anki.login("me@example.org", "wrong"),
            Err("AnkiWeb did not accept the login: wrong password".to_string())
        );
        assert!(!anki.logged_in());
        assert_eq!(anki.login("me@example.org", "right"), Ok(3));
        assert_eq!(anki.email().as_deref(), Some("me@example.org"));
    }
}
