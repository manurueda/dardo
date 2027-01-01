# Contributing

```sh
./check.sh
```

is what has to pass: format, lints with every warning an error, and all tests.
It needs Rust 1.92 or later and nothing else, no key and no network. On a Mac it
takes some minutes the first time. [ARCHITECTURE.md](ARCHITECTURE.md) says where
things are and which rules the code keeps.

## Tests

- A test comes with the change, and fails without it.
- It checks what a part does for whoever uses it, not how. The stand-ins for the
  rest are in the `testing` module of each crate.
- No test uses the network, waits for real time, looks at the real screen or
  posts a real event. Time is tokio's paused clock.
- On GitHub a Linux and a Windows run them, for each pull request. Of `mac/` the
  Linux tests the `app`, which has no windows, and what calls no macOS in `system`,
  `eyes`, `hands`, `update` and `stage`. The rest is only read there, by the
  lints, and tested on a Mac before a release: if you change something in `mac/`,
  run `./check.sh` on yours.
- What needs a real Mac runs only when you ask for it, with the screen unlocked
  and the permissions given to your terminal. It acts in windows of its own:

  ```sh
  DARDO_MAC=1 cargo test -p dardo-hands -p dardo-eyes -p dardo-stage --test mac
  ```

  Two open something of the system for a moment and change nothing in it: the
  Control Center, and some pages of System Settings.

  ```sh
  DARDO_MAC=1 cargo test -p dardo-eyes --test on_top
  DARDO_MAC=1 cargo test -p dardo-hands --test settings
  ```

  One scrolls a page in a window of its own, and in a Chrome with a profile of
  its own, which closes again:

  ```sh
  DARDO_MAC=1 cargo test -p dardo-hands --test scroll
  ```

  One drags a tab in a window of its own, which nobody sees, and goes to others
  by their names:

  ```sh
  DARDO_MAC=1 cargo test -p dardo-hands --test tabs
  ```

  One says no to dialogs that nobody sees:

  ```sh
  DARDO_MAC=1 cargo test -p dardo-hands --test cancels
  ```

  One brings two files with a Chrome that has a window and a profile of its own,
  and hears when each is whole and what it is called:

  ```sh
  DARDO_MAC=1 cargo test -p dardo-hands --test downloads
  ```

  One clicks into two windows of its own while others are in front, and says how
  long that takes. It has the pointer and the keys for some seconds, and nobody may
  touch the Mac meanwhile:

  ```sh
  DARDO_MAC=1 cargo test -p dardo-hands --test behind
  ```

  One types after it has opened something: four small apps of its own, of which one
  only starts another one, and one never shows. It has the front and the keys for
  some seconds, and nobody may touch the Mac meanwhile:

  ```sh
  DARDO_MAC=1 cargo test -p dardo-hands --test late
  ```

  One types and presses shortcuts in a small app of its own, in front and behind the windows, and
  says how long a text takes. It has the front and the keys for some seconds, and nobody may touch
  the Mac meanwhile:

  ```sh
  DARDO_MAC=1 cargo test -p dardo-hands --test typed
  ```

  One works behind a window of its own that covers the screen and has the keys: in
  an app that it makes for that, and in a Chrome with a profile of its own. It says
  of each thing whether it was done, whether Dardo saw it, and whether the front,
  the pointer and the keys stayed. It takes a minute, and closes everything as soon
  as somebody touches the Mac:

  ```sh
  DARDO_MAC=1 cargo test -p dardo-mac --test behind
  ```

  One shows a dialog for some seconds, and measures how soon the app knows of it.
  Nobody may touch the Mac meanwhile:

  ```sh
  cargo test -p dardo-app --lib -- --ignored --nocapture a_real_dialog
  ```

  One opens a tiny app without a window, which brings itself up to date.

  ```sh
  DARDO_MAC=1 cargo test -p dardo-update --test mac
  ```

- To see the windows of the app without the app:
  `cargo run -p dardo-ui --example shots -- some/folder`.

## A release

```sh
mac/program/package/release.sh NOTES.md
```

says what it would do with a `main` that is pushed, and `--publish` does it. Every
app that is out takes the new version as soon as nobody uses it. Its certificate
has to be the one of the last release: without it, no app takes anything any more.

## What a change must not do

1. Act in a dry run or in Guide, or around the gate.
2. Send anything to anybody whom the user did not agree to. No statistics, ever.
3. Put a key, a password or what is on somebody's screen in a log, an error or a
   test.
4. Bring an SDK of a vendor. A request is a URL, headers and JSON.
5. Bring a dependency without an exact version and a reason, or a file of others
   without its license beside it.

## A language, or a sentence of one

[docs/languages.md](docs/languages.md) says how. It takes no Rust.

## Another model, judge or speech model

- **Who thinks**: a row in `brain/providers/src/table`, with the page that says it.
  That is all for whoever speaks a protocol that Dardo speaks. Another protocol is
  a file in `brain/models/src` that offers `Model`, and an arm in `make.rs`.
- **Who judges**: the same in `brain/decide/src`, with `Decider`.
- **Only to try a model** you need no code: [ten orders](docs/models.md#try-one-yourself)
  tell a lot.
- **A speech model**: its files with their hashes in
  `brain/speech/src/on_device/catalog.rs`, and how to run it beside the others in
  `engine`. Measure it first against those that are there:
  [BENCHMARKS.md](BENCHMARKS.md).
- **Who gets it**: the name in that row. Of whoever only listens, talks or judges
  it is in `brain/kernel/src/recipient.rs`.
