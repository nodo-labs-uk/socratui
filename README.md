<h1 align="center"><img src="docs/media/banner.svg" width="640" alt="Socratui: a Socratic tutor in your terminal"></h1>

<p align="center"><b>A tutor in your terminal that teaches by asking, and remembers what you know.</b><br>
A skill map that persists, spaced review by questioning, and flashcards you can take to Anki.<br>
<sub>Linux · Rust · Claude, GPT, open or local models · MIT</sub></p>

Tell Socratui what you want to learn. The tutor splits the topic into subskills and asks a few questions to find your level. Then it teaches by asking, one question at a time. A wrong answer gets a narrower question, and a right one sometimes gets a push-back. Each subskill has a level from 0 to 5 that you earn on evidence. What you work through becomes flashcards. The concepts you've learnt come back on a spaced schedule, and the tutor reviews them with new questions. Everything is kept between sessions, so the next one picks up where you left off.

![A new topic from start to finish: the diagnostic, a wrong answer met with a narrower question, levels set, flashcards made and reviewed, then a concept review a day later](docs/media/hero.svg)

> [!TIP]
> **Quickest install: paste this into Claude Code and let it do the setup.**
>
> ```text
> Set up Socratui (https://github.com/nodo-labs-uk/socratui) for me.
>
> 1. Install it: download socratui-x86_64-linux.tar.gz from the latest release
>    (https://github.com/nodo-labs-uk/socratui/releases/latest), or clone the
>    repo and run `cargo install --path .`.
> 2. Make sure `socratui` is on my PATH.
> 3. Tell me to run `socratui` in a terminal. On first start it asks which
>    model to use, unless ANTHROPIC_API_KEY, OPENAI_API_KEY, HF_TOKEN, OPENROUTER_API_KEY or OPENCODE_API_KEY is set.
>
> Don't change anything else.
> ```

**Contents:** [Design principles](#design-principles) · [Learning](#learning) · [Flashcards](#flashcards) · [Concept review](#concept-review) · [History](#history) · [Learning plan](#learning-plan) · [Models](#models) · [Keys](#keys) · [Compared with other tools](#compared-with-other-tools) · [Install](#install) · [Files](#files) · [Development](#development) · [Licence](#licence)

## Design principles

- **The tutor teaches by asking.** It asks one question and waits. A wrong answer gets a narrower question that shows the gap in your reasoning. The tutor explains directly only after two or three tries, then tests the same idea from another angle. A right answer sometimes gets *"are you sure?"*, so you learn to defend it.
- **You earn each level.** A subskill goes from 0 (*unaware*) to 5 (*can teach it*). A level goes up only after two independent correct checks, and one of them must be unprompted. Level 5 needs an edge case handled and a clear explanation. The app logs every change with the reason.
- **It remembers you.** Topics, levels, sessions and the tutor's own notes live in one SQLite file. A new session starts with the skill map, the notes and the end of the last session. The tutor knows where you were without resending every old conversation.
- **Concepts get reviewed as well as cards.** Each concept you have learnt comes due on a spaced schedule. A review is a short Socratic session on the due concepts. The tutor grades your recall, which sets the next due date, and lowers the level if you've lost it.
- **Flashcards come from your own work.** The tutor makes cards from what you have worked through, never from material you haven't met. Review them in the app, or export them to Anki.
- **You choose the model:** Claude, OpenAI, open models through Hugging Face, hundreds of models through OpenRouter, coding models with an OpenCode Go subscription, or a model on your own machine through llama.cpp.
- **The keyboard comes first, and the keys follow vim:** `j` `k`, `gg` `G`, `h` back and `l` open, `dd` to delete, and a normal mode in the chat for moving around the lesson. Each screen lists its keys along the bottom.

## Learning

1. **`n` starts a topic.** Type what you want to learn, and choose the aim: level 4 (*can do it independently*) or level 5 (*can teach it*).
2. **The tutor places you.** It builds the skill map, runs a short diagnostic and proposes where to start.
3. **`Enter` continues a topic** later, with the tutor picking up from its notes. The skill map beside the chat changes as levels do.

![Continuing a topic: the tutor recalls a past mistake, asks for a prediction about some code, pushes back on the right answer, and raises the level when it holds](docs/media/learn.svg)

When the shape of an idea matters, the tutor draws a small text diagram, often with a gap for you to fill or a wrong arrow to find. Code and diagrams keep their layout in the chat, on cards and in the Anki export. For nodes and arrows it can write a Graphviz graph instead: the chat shows its source, and **`Ctrl+O` opens it as a picture** in your image viewer.

You can say *show progress*, *harder*, *easier* or *just tell me* at any time. The course ends when every subskill reaches the aim, after a final mixed assessment.

## Flashcards

- **Making cards.** The tutor saves a card when you have worked through a fact worth memorising. `Ctrl+F` asks for cards on what you have covered so far.
- **Reviewing.** `f` on the home screen reviews every card that is due, across topics. `Space` shows the answer, and `1`-`4` grade it: *again*, *hard*, *good*, *easy*. Each button shows the next interval. A card you get wrong comes round again before the review ends.
- **Adding cards to Anki.** With an AnkiWeb account, `e` adds the new cards to your Anki collection and syncs it, so they reach Anki on your other devices. The Anki app does not need to be open, or even installed, where Socratui runs. Socratui offers to connect AnkiWeb the first time it opens, and the AnkiWeb row in settings (`s`) connects it later. It asks for your AnkiWeb email and password, keeps only the login key, and downloads your collection into Socratui's data folder. The first time, it also installs Anki's Python library into its own environment (with `uv` if you have it), which takes a minute. To use a Python that already has the library, set `anki_python` in `config.json`.

  The first time a topic has cards to send, Socratui asks for its deck: a new one (`Socratui::<topic>` unless you type another name) or one you already have. Later cards from that topic go to the same deck, and `a` on the home screen changes it. Each card is sent once, with tags for the topic and subskill. If AnkiWeb ever asks for a full sync, Socratui stops and says so; sync once in the Anki app to choose which side to keep.
- **Exporting to a file.** Until AnkiWeb is connected, `e` writes every card to `anki-export.txt` in Anki's text format, with a deck per topic (`Socratui::<topic>`). In Anki, use File > Import.

![Reviewing due flashcards with good, again and easy, then exporting them for Anki](docs/media/cards.svg)

## Concept review

A subskill comes due for review the day after it first reaches level 1, then on a growing interval. The home screen counts what is due per topic, and **`r` reviews that topic's due concepts.** The tutor asks one or two recall questions per concept, with no hints, then records a grade:

- **A good answer** pushes the next review further out.
- **A miss** brings it back sooner, and can lower the level.

![Reviewing two due SQL concepts: one answered at once, one only after a narrower question, so its level drops and it comes back tomorrow](docs/media/review.svg)

Cards and concepts share one scheduler, in the style of SM-2:

| Answer | Next review |
|---|---|
| first good answer | in 1 day |
| second | in 3 days |
| after that | the interval times an ease factor that starts at 2.5 |
| missed card | in 10 minutes |
| missed concept | the next day |

## History

The home screen shows each topic's progress, its recent level changes with the reasons, and the tutor's notes. **`H` lists every session** with its token count, and `Enter` opens one to read.

![The session history, opening a past review and a past lesson](docs/media/history.svg)

## Learning plan

A learning plan is a JSON file that lists skills to learn, each with a weight. Any tool can write one: the format is in [docs/plan-format.md](docs/plan-format.md).

**The plan is off by default.** To turn it on, press `s` for settings, move to *Learning plan* and choose *On*. Socratui then reads `plan.json` in its data folder. To use another file, set *Plan file* in settings; an empty value goes back to `plan.json`. While the plan is off, Socratui never reads the file and `p` does nothing.

**`p` opens the plan.** Skills are ranked by weight and by how far you are from the aim, so the next skill to learn comes first. A skill that another one builds on, and that you know little of, moves up and says `before` the skill it unlocks. `Enter` starts a topic for the skill, with a hint about where you are likely to start, or continues the topic you already have. Your levels in that topic then move the skill down the list, and a skill that reaches the aim goes to *Done*.

The plan can also suggest tracks to branch out into. `b` follows a track, and its skills move up the list until you unfollow it. Socratui reads the file again when it changes, so a tool can replace it at any time.

## Models

**On first start,** Socratui uses the first of `ANTHROPIC_API_KEY`, `OPENAI_API_KEY`, `HF_TOKEN`, `OPENROUTER_API_KEY` or `OPENCODE_API_KEY` it finds. With none set, it asks you to:

1. Pick a provider.
2. Paste the key, or give the server's address.
3. Confirm the model.

Later, press `s` for settings and `Enter` on *Model* to open the same dialog. The key is saved in a file only you can read.

![First start with no key set: choosing a local model, then switching to Anthropic with a key](docs/media/setup.svg)

**`m` switches the model** from any screen, in the middle of a lesson too. The picker asks the provider which models it offers (for Hugging Face, OpenRouter and OpenCode Go, only those that support tool calls), and shows a built-in list until the answer arrives. Type to filter, `Ctrl+N` and `Ctrl+P` move, and `Enter` uses the highlighted model, or the name you typed when nothing matches.

![m opens the model picker: moving through the provider's models, then filtering to Sonnet](docs/media/model.svg)

| Provider | Asks for | Default model |
|---|---|---|
| Anthropic | API key | `claude-fable-5-2` |
| OpenAI | API key | `gpt-5.6-sol` |
| Hugging Face | token | `openai/gpt-oss-120b` |
| OpenRouter | API key | `anthropic/claude-sonnet-5.5` |
| Local model | server address, `http://localhost:8080/v1` by default | whatever the server loaded |
| OpenCode Go | subscription API key | `deepseek-v4.1-flash` |

> [!NOTE]
> **The model must support tool calls,** because the tutor changes the skill map, cards and notes through them. For llama.cpp, start the server with `llama-server -m model.gguf --jinja`. The Local option works with any server that speaks OpenAI's chat completions API without a key, such as Ollama. Small models follow the method less reliably than large ones.

**Privacy and cost.** Your conversations go to the provider you choose. With a local model, they stay on your machine. The token count for each session is under the chat. With Anthropic, earlier turns are read from the prompt cache, which costs less than sending them again.

## Keys

The keys follow vim. **The chat has two modes,** as vim does:

- **Insert mode** is where you type your answer. The chat starts in it.
- **Normal mode** is for moving around the lesson. `Esc` switches to it, `i` goes back to typing, and the answer box says NORMAL.

The arrows and `PgUp` `PgDn` work everywhere too.

**Lists and screens**

| Key | What it does |
|---|---|
| `j` `k` | down, up |
| `gg` `G` | first, last |
| `l` `Enter` | open |
| `h` `q` `Esc` | back |
| `m` | choose the model |

**Home**

| Key | What it does |
|---|---|
| `n` | new topic |
| `p` | the learning plan, once it is on in settings |
| `r` | review the topic's due concepts |
| `f` | review the flashcards that are due |
| `H` | session history |
| `e` | add the new flashcards to Anki, or export them all to a file until AnkiWeb is connected |
| `a` | choose the topic's Anki deck |
| `s` | settings: the model, AnkiWeb, and the learning plan on or off |
| `dd` | delete the topic, with its sessions and cards, after a confirmation |
| `q` | quit |

**Learning plan**

| Key | What it does |
|---|---|
| `Enter` | start or continue the skill's topic; on *Done*, show or hide the skills there |
| `b` | follow or unfollow the track |
| `Tab` `q` | back to the topics |

**Chat, insert mode**

| Key | What it does |
|---|---|
| `Enter` | send your answer |
| `Alt+Enter`, `Ctrl+J` | new line |
| `Ctrl+A` `Ctrl+E` | start, end of the line |
| `Alt+B` `Alt+F`, `Ctrl+←` `Ctrl+→` | a word back, forward |
| `Ctrl+W` | delete the word before the cursor |
| `Ctrl+U` `Ctrl+K` | delete to the start, to the end of the line |
| `Ctrl+D`, `PgUp` `PgDn` | scroll half a page down; a page up, down |
| `Ctrl+F` | make flashcards for what you have covered |
| `Ctrl+O` | open the latest graph as a picture |
| `Ctrl+R` | retry after an error |
| `Esc` | normal mode |

The editing keys from `Ctrl+A` to `Ctrl+K` work in every text box.

**Chat, normal mode**

| Key | What it does |
|---|---|
| `i` `a` `I` `A` | type: at the cursor, after it, at the line start, at the end |
| `h` `l` | move the cursor in your answer left, right |
| `w` `b` `e` | next word, word back, end of the word |
| `0` `^` `$` | start of the line, first character, end |
| `x` `D` | delete the character, delete to the end of the line |
| `j` `k` | scroll a line |
| `Ctrl+D` `Ctrl+U` | half a page down, up |
| `gg` `G` | top, end |
| `Ctrl+F` | make flashcards for what you have covered |
| `Ctrl+O` | open the latest graph as a picture |
| `m` | choose the model |
| `q` `Esc` | back (`h` too, in a past session) |

**Flashcards**

| Key | What it does |
|---|---|
| `Space` | show the answer |
| `1`-`4` | again, hard, good, easy |
| `dd` | delete the card, after a confirmation |
| `h` `q` `Esc` | back |

## Compared with other tools

| | Socratui | A tutor prompt in a chat | [Anki](https://apps.ankiweb.net) |
|---|---|---|---|
| Teaches by asking questions | ✓ | ✓ | – |
| Skill map with levels | ✓ kept between sessions | for one conversation | – |
| Reviews concepts on a schedule | ✓ by questioning | – | – |
| Flashcards | ✓ made by the tutor | – | ✓ you write them |
| Spaced repetition of cards | ✓ SM-2 style | – | ✓ SM-2 or FSRS |
| Runs in | terminal | chat app | desktop, mobile, web |

Anki is the better place to keep a large deck for years, which is why Socratui exports to it.

## Install

The prompt at the top of this page does this for you. By hand: take the binary from the [latest release](https://github.com/nodo-labs-uk/socratui/releases/latest):

```sh
curl -fsSL https://github.com/nodo-labs-uk/socratui/releases/latest/download/socratui-x86_64-linux.tar.gz | tar xz
install socratui-x86_64-linux/socratui ~/.local/bin/
```

or build it from source with `cargo install --path .`. Then run `socratui`.

## Files

Everything is in `~/.local/share/socratui/`, or in `$SOCRATUI_DATA_DIR` if set:

- `socratui.db`: topics, subskills and levels, every level change, sessions and their messages, and flashcards with their review history.
- `config.json`: the provider, its address, the key and the model, and the learning plan settings (`plan_enabled`, `plan_path`). Only you can read it.
- `anki-export.txt`: written by `e` until AnkiWeb is connected.
- `anki-python/`: the Python environment with Anki's library.
- `anki/`: the Anki collection, the AnkiWeb login key and the script that uses Anki's library.
- `plan.json`: the learning plan, if you have one.

`SOCRATUI_MODEL` overrides the saved model name for one run.

Socratui was called Socratik. On first start, it moves an existing `~/.local/share/socratik/` folder to the new name.

## Development

`cargo test` runs the tests. `demo/record.py` re-records the videos. It runs the app in a private tmux server, next to a stand-in model server that answers from a script. It needs no API key and costs nothing. Pushing a `v*` tag builds a release.

## Licence

[MIT](LICENSE): use it, change it and share it, for anything.

The tutor's method and much of its prompt come from the [socratic-tutor](https://github.com/janestreet/agent_skills/tree/master/socratic-tutor) skill in Jane Street's [agent_skills](https://github.com/janestreet/agent_skills) (MIT, © 2026 Jane Street Group, LLC). [LICENSE](LICENSE) includes its notice.

---

Socratui was built with [Claude Code](https://claude.com/claude-code). Issues, PRs and other contributions are welcome.
