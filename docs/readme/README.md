# The README, in every language

[README.md](../../README.md) and the pages beside this one are made. Nobody edits them.

| What | Where |
|---|---|
| Every word, also those inside the pictures | `texts/en.md`, `texts/es.md` and so on: one file for each language |
| What stands where on the page | `page.md`, for all languages |
| How the pictures look | `pictures/`, for all languages |

## Change a text

1. Change it in `texts/en.md`, and in the other languages. Each heading is the name of a text, and what is under it is the text.
2. `cargo run -p dardo-readme` writes all pages.
3. Is the text inside a picture? Then `docs/readme/pictures.sh` draws them again. `docs/readme/pictures.sh es` draws only the Spanish ones. The one that moves is made by `node docs/readme/pictures/film.mjs`, which takes a language too.

A test fails when a page is older than its texts, when a language lacks a text, or when a picture is not there.

No test sees that a text says something else in another language by now. What has changed in English since somebody last worked on the French one:

```sh
git diff $(git log -1 --format=%h -- docs/readme/texts/fr.md) -- docs/readme/texts/en.md
```

`pictures/window/` has Dardo's own window, and its own code draws that, on a Mac: `cargo run -p dardo-ui --example shots -- FOLDER`, and
then `cwebp -q 92 FOLDER/say-en-dark.png -o docs/readme/pictures/window/en-dark.webp`, and so on. Do that when the window has changed.

It has the card that asks before a payment, too, in every language: `cargo run -p dardo-stage --features testing --example payments -- FOLDER
readme`, then `cwebp -q 90 FOLDER/pay-en-dark.png -o docs/readme/pictures/window/pay-en-dark.webp`, and so on.

## The two recordings with a clock

They show Dardo at work, under “How fast is it?”. The page has them beside each other, and on a phone one below the other.

| File in `assets/readme/en` and `assets/readme/es` | What it is |
|---|---|
| `message.webp`, `cart.webp` | The recording: 820 × 1440 pixels, 30 pictures a second, 8.5 seconds, and again |
| `message-still.webp`, `cart-still.webp` | Its last picture, for who has motion turned off |

- Each is one take, with nothing cut and nothing made faster. Only the last picture stands longer, so that both last 8.5 seconds.
- The words above the window light up when they are said. The clock starts at the end of the last word and stops when Dardo says that it is done. Both times come from the recording.
- They are tries of the table in [BENCHMARKS.md](../../BENCHMARKS.md#whole-jobs-spoken), with a computer voice, a made-up chat and a made-up shop. In English the message is one of two tries (1.49 and 1.51 s), and the cart the third quickest of four (1.57 to 1.82 s). In Spanish there was one try of each.
- The languages in `FILMED` in `src/page.rs` have recordings of their own. The others show the English ones, and their texts say that the voice speaks English.
- In a new recording the times are others: change them in `speed.clock`, `message.shows` and `cart.shows`, in every language that shows it. And look at each picture first, for names, addresses and windows that are nobody's business.
- The recordings are not in the repository, nor is the script that puts the words and the clock on them.

## Add a language

1. Copy `texts/en.md` to `texts/nl.md`, and translate what is under the headings. The headings stay. The first line is the name of the language, as it calls itself.
2. Add `"nl"` to `LANGUAGES` in `src/main.rs`. That is also the order of the links at the top of the page.
3. `docs/readme/pictures.sh nl`, and then `cargo run -p dardo-readme`.
4. Let somebody else read it who speaks the language.

## What to keep in mind

- `{root}` in a link is the way to the root of the repository. `{windows}` is the number of languages that the windows of Dardo are in: the page counts them. `<br>` begins a new line, `*word*` in what Dardo says is what matters in it.
- `write.sure` says how many letters of `write.heard` are bright: that far Dardo is sure of the words.
- The film at the top is not in the repository: a page plays only what was uploaded to GitHub. Drop a new one into a new issue, which need not be sent, and put the address that it gets in `page.md`, on a line of its own.
- The pictures make room for long words by themselves. Look at them all the same.
- Dardo's own letters are Latin. For all others the system has some: `--letters` in `pictures/kit.css` says which, and `--close` how close they stand.
- What one says to Dardo on the page has to work: “Open Notes” without Claude, and the words for no, stop and paying as `brain/text/src/answers.rs` has them.
- What stands in Dardo's own windows has the words that they have on a Mac in that language: `brain/language/texts` has them. A page has them from there, word for word: **Allow**, **Quit**, **Open at login**.
- A number comes from [BENCHMARKS.md](../../BENCHMARKS.md), or from the page that `compare.sources` names. Change both together.
