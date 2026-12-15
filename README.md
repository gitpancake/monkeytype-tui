<p align="center">
  <img src="docs/banner.svg" alt="monkeytype-tui: typing tests in your terminal" width="100%">
</p>

<p align="center">
  <a href="https://github.com/gitpancake/monkeytype-tui/actions/workflows/ci.yml"><img src="https://github.com/gitpancake/monkeytype-tui/actions/workflows/ci.yml/badge.svg?branch=main" alt="ci"></a>
  <a href="https://github.com/gitpancake/monkeytype-tui/releases"><img src="https://img.shields.io/github/v/release/gitpancake/monkeytype-tui?sort=semver&label=version" alt="version"></a>
  <a href="https://crates.io/crates/monkeytype-tui"><img src="https://img.shields.io/crates/v/monkeytype-tui.svg" alt="crates.io"></a>
  <img src="https://img.shields.io/badge/rust-2021_edition-orange" alt="Rust 2021 edition">
  <a href="LICENSE"><img src="https://img.shields.io/github/license/gitpancake/monkeytype-tui" alt="MIT licence"></a>
</p>

Take a typing test without leaving your terminal.

`monkeytype` is a small terminal client for [monkeytype.com](https://monkeytype.com). It runs a timed test in any shell or tmux pane, works out your speed and accuracy on your machine, and can send the result to your monkeytype account.

- **One binary.** Install it with `cargo` and run `monkeytype`.
- **Live numbers.** Words per minute and accuracy update as you type.
- **A results screen.** Speed, raw speed, accuracy, consistency and character counts, with one key to go again.
- **Sync is your choice.** Nothing leaves your machine until you press `s` on the results screen.
- **Works offline.** The word list is built in.

**Contents:** [Quick start](#quick-start) · [Usage](#usage) · [Keys](#keys) · [Sync to monkeytype.com](#sync-to-monkeytypecom) · [How it works](#how-it-works) · [Known gaps](#known-gaps) · [Contributing](#contributing) · [Releases](#releases) · [Tests](#tests) · [Licence](#licence)

## Quick start

You need a stable [Rust toolchain](https://rustup.rs).

```sh
cargo install monkeytype-tui
monkeytype
```

The crate is `monkeytype-tui`. The command it installs is `monkeytype`, in `~/.cargo/bin/`. Make sure that folder is on your `PATH`.

Start typing and the 30 second clock starts with your first key. Press `Esc` to quit.

To build from a clone instead:

```sh
git clone https://github.com/gitpancake/monkeytype-tui
cd monkeytype-tui
cargo install --path .
```

This is what a test looks like:

```
┌monkeytype-tui──────────────────────────────────────────────┐
│ time 23.4s / 30s   chars 84                                │
└────────────────────────────────────────────────────────────┘
┌type────────────────────────────────────────────────────────┐
│ the quick brown fox jumps over the lazy dog and runs back  │
│ to the den where it sleeps until morning                   │
└────────────────────────────────────────────────────────────┘
┌────────────────────────────────────────────────────────────┐
│ wpm 78.3   acc 96.4%   esc to quit                         │
└────────────────────────────────────────────────────────────┘
```

The clock on the left counts down. Letters you got right turn white, wrong ones turn red and underlined, and letters you typed past the end of a word are magenta.

## Usage

```
monkeytype [--time SECONDS] [--words COUNT] [--no-sync]
```

| Option | What it does |
| --- | --- |
| `-t`, `--time <TIME>` | Length of the test in seconds. The default is 30. |
| `-w`, `--words <WORDS>` | Show a fixed number of words in place of a clock. It overrides `--time`. The test ends when you type the last word correctly, or press space after it. |
| `--no-sync` | Never send a result. Pressing `s` shows `sync disabled (--no-sync)`. |
| `-h`, `--help` | Print help. |

```sh
monkeytype                       # 30 second test
monkeytype --time 60             # 60 second test
monkeytype --time 30 --no-sync   # never send the result
```

## Keys

During a test:

| Key | Action |
| --- | --- |
| any letter | Type it |
| `Space` | Move to the next word. Letters you skipped count as errors. |
| `Backspace` | Delete the last letter of the current word. You cannot go back to an earlier word. |
| `Esc` / `Ctrl-C` | Quit without a result |

On the results screen:

| Key | Action |
| --- | --- |
| `r` | Start a new test with the same settings |
| `s` | Send this result to monkeytype.com |
| `q` / `Esc` / `Ctrl-C` | Quit |

## Sync to monkeytype.com

Sync is optional and experimental.

1. Create an ApeKey in your account on [monkeytype.com](https://monkeytype.com/account).
2. Export it in your shell:

   ```sh
   export MONKEYTYPE_APE_KEY=your_key_here
   ```

3. Finish a test and press `s` on the results screen.

The result is sent as a `POST` to `https://api.monkeytype.com/results` with the key in an `Authorization: ApeKey` header. The results screen then shows one of:

| Message | Meaning |
| --- | --- |
| `synced: <id>` | The server accepted the result. |
| `sync failed: ...` | The server said no, or could not be reached. The server's own message is included. |
| `no MONKEYTYPE_APE_KEY set — cannot sync` | The variable is unset or empty. |
| `sync disabled (--no-sync)` | You started with `--no-sync`. |

Your local numbers stay on screen whatever the server says.

Expect rejections. The request sends zero for the key spacing and key duration averages, because the client does not time single keystrokes. `CLAUDE.md` lists what is known about the server's checks.

Do not use this to submit results you did not type.

## How it works

```mermaid
flowchart LR
    cli["main.rs<br/>read the options"] --> typing["ui.rs<br/>typing screen"]
    words["words.rs<br/>pick random words"] --> typing
    typing -->|"each key"| state["test.rs<br/>record it, sample once a second"]
    state -->|"time is up"| results["ui.rs<br/>results screen"]
    results -->|"r"| typing
    results -->|"s"| api["api.rs<br/>POST /results"]
    api -->|"status line"| results
```

1. `main.rs` reads the options with `clap` and loads `MONKEYTYPE_APE_KEY` from the environment.
2. `words.rs` picks words at random from a built-in list of 200 common English words.
3. `ui.rs` draws the typing screen and passes each key to the `Test` in `test.rs`. The clock starts on the first key.
4. `test.rs` records every letter. Once a second it notes how many letters were right, how many were typed and how many errors there have been.
5. When the time is up, `finalize` turns that record into a result and `ui.rs` shows the results screen.
6. `s` hands the result to `api.rs`, which sends it. `main.rs` then shows the results screen again with a status line.

The numbers are worked out like this:

| Number | Formula |
| --- | --- |
| `wpm` | correct characters ÷ 5, per minute |
| `raw` | all typed characters ÷ 5, per minute |
| `accuracy` | correct ÷ typed × 100 |
| `consistency` | (1 − standard deviation ÷ mean) × 100, over the once-a-second speed samples |

The space after a word counts as one typed character. It counts as correct only if you typed that word with no mistakes.

A test shorter than one second is scored as if it took one second.

| File | Job |
| --- | --- |
| `src/main.rs` | The command line, and the loop between the screens and sync. |
| `src/ui.rs` | Drawing and key handling for both screens. No maths. |
| `src/test.rs` | The state of a test, and the maths that turns it into a result. |
| `src/words.rs` | The word list and the random pick. |
| `src/api.rs` | The request to `/results`. |
| `src/config.rs` | Reads `MONKEYTYPE_APE_KEY`. |

## Known gaps

- English only, from one 200-word list.
- No timing of single keystrokes, so synced results may be rejected.
- Consistency is a simpler formula than the one monkeytype.com uses, so the number can differ from the site's.
- No quotes, punctuation, numbers or themes, and no personal-best tracking.

## Contributing

Pull requests are welcome. Before you open one, run:

```sh
cargo clippy --all-targets -- -D warnings
cargo build --release
```

If you change `Cargo.toml`, commit `Cargo.lock` with it. Think twice before adding a dependency: build time matters for a tool you start many times a day.

To try a change:

```sh
cargo run --release -- --time 30 --no-sync
```

## Releases

Versions follow [semantic versioning](https://semver.org/). The `version` in `Cargo.toml` is the source of truth.

To cut a release:

1. On a branch, change `version` in `Cargo.toml` and run `cargo build` so `Cargo.lock` picks it up.
2. Open a pull request with both files and merge it.

When the new version lands on `main` and CI passes, the workflow creates the `v0.2.0` tag and a GitHub release. The release notes list every pull request merged since the last release. If the version did not change, nothing happens. Nobody pushes a tag by hand.

A release is a named point in history. The workflow does not build binaries and does not publish to crates.io.

All releases are on the [releases page](https://github.com/gitpancake/monkeytype-tui/releases).

## Tests

Unit tests for the typing model live in `src/test.rs`. CI runs these on every push to `main` and every pull request, in `.github/workflows/ci.yml`:

```sh
cargo fmt --all -- --check
cargo clippy --all-targets -- -D warnings
cargo build --release
cargo test
```

## Licence

MIT. See [`LICENSE`](LICENSE).
