# The README, in every language

[README.md](../../README.md) and the pages beside this one are made. Nobody edits them.

| What | Where |
|---|---|
| Every word, also those inside the pictures | `texts/en.md`, `texts/es.md` and so on: one file for each language |
| What stands where on the page | `page.md`, for all languages |
| How the pictures look | `pictures/`, for all languages |
| The card beside what one can say | `src/card.rs`, once for all languages |
| The chart of the stars | The branch `stars`, where GitHub draws it again with every star |

## Change a text

1. Change it in `texts/en.md`, and in the other languages. Each heading is the name of a text, and what is under it is the text.
2. `cargo run -p dardo-readme` writes all pages, and the card.
3. Is the text inside a picture? Then `docs/readme/pictures.sh` draws them again. `docs/readme/pictures.sh es` draws only the Spanish ones. The one that moves is made by `node docs/readme/pictures/film.mjs`, which takes a language too.

A test fails when a page or the card is older than what it is made of, when a language lacks a text, or when a picture is not there.

No test sees that a text says something else in another language by now. What has changed in English since somebody last worked on the French one:

```sh
git diff $(git log -1 --format=%h -- docs/readme/texts/fr.md) -- docs/readme/texts/en.md
```

`pictures/window/` has Dardo's own window, and its own code draws that, on a Mac: `cargo run -p dardo-ui --example shots -- FOLDER`, and
then `cwebp -q 92 FOLDER/say-en-dark.png -o docs/readme/pictures/window/en-dark.webp`, and so on. Do that when the window has changed. A
language that has none there shows the English one.

It has the card that asks before a payment, too, in every language: `cargo run -p dardo-stage --features testing --example payments -- FOLDER
readme`, then `cwebp -q 90 FOLDER/pay-en-dark.png -o docs/readme/pictures/window/pay-en-dark.webp`, and so on.

## The card beside what one can say

It has no words, because what one can say is text of the page. So one card is enough for all languages: `assets/readme/card-*.svg`, and
`cardphone-*.svg`, which is high and narrow, each dark and light. It takes 8 to 10 KB to load, where a film of it would take 700.

- It moves by itself, and is still for whoever has motion turned off. The file sees to that, so the page needs no other one for them.
- For a phone its `<picture>` says `prefers-color-scheme:dark`, without a space. Whoever has set GitHub itself to dark gets the first picture
  whose condition has that space, and the rest of the condition no longer counts: they would see the card for a phone on a computer.

## The giraffe beside what one can say

| File in `assets/readme/en` | What it is |
|---|---|
| `giraffe.webp` | The recording: 820 × 1440 pixels, 30 pictures a second, 31 seconds, and again |
| `giraffe-still.webp` | Its last picture, for who has motion turned off |

- It is one take of the app on a Mac of GitHub, and nothing in it is faster than it was. Only a wait is cut: Claude needed 7.6 seconds
  until its first line, and 1.2 of them are left.
- No account goes to GitHub. So Claude was asked before, with all that Dardo sends, and a script gave back what it wrote, each piece as
  late as it had come. It is one of five giraffes.
- On a Mac of GitHub a rest of 15 ms lasts 50, and the pen would creep. `sudo sysctl -w kern.timer.coalescing_enabled=0` ends that.
- A computer voice speaks. The page is [JS Paint](https://jspaint.app), in its look “Modern”.
- There is an English one only: `ENGLISH` in `src/page.rs` says so, and the texts of the others say it, too.
- In a new recording the wait is another: change it in `giraffe.shows`, in every language.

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

## The chart of the stars

Nobody has to do anything. [`stars.yml`](../../.github/workflows/stars.yml) runs on GitHub as soon as somebody gives a star, and once an hour.
`stars.sh` draws the chart again, light and dark, and it goes to the branch `stars`, from where all pages take it. In `stars.txt` beside it is an hour and how many, nothing of who gave them.

To see how a change of `src/stars.rs` looks: `docs/readme/stars.sh target/stars`.

## What stands where

`page.md` is Markdown, with these in double braces:

| What `page.md` says | What the page has there |
|---|---|
| `{{list.text}}` | The text of that name. A text may name others. |
| `{{line say.long.1}}` | The text of that name on one line, without its `<br>`. |
| `{{picture NAME WIDTH}}` | The picture, dark or light, as wide as that. A third word names another picture for a phone: `{{picture how 720 howphone}}`. |
| `{{moving NAME WIDTH}}` | A picture that moves, and the one that stands still for whoever wants nothing to move. |
| `{{film NAME WIDTH}}` | A recording, the same in dark and light, and its last picture for whoever wants nothing to move. With `right` after the width, the text stands at its left. |
| `{{sign yes}}` | One of the signs of the table: `ours`, `yes` or `no`, from `assets/readme`. Who does not see it reads the text `sign.yes`. |
| `{{folded questions.text}}` | Each question of the text, folded: what is bold is the question, and what follows is the answer. |

The page is long enough. Whatever comes in new, something else goes, or it stands in a fold.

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
- `ais.names` are the AIs over the line to paste: each name, and in brackets the program that takes the line. The picture
  shows the name alone, and its words say both. It has to be a program that opens an address and runs commands on the computer.
  `pictures/ais/` has their signs, unchanged: that of ChatGPT is from openai.com, that of Gemini from gemini.google.com, that of Grok
  from grok.com, and the others are as [Simple Icons](https://simpleicons.org) and [logggos](https://www.logggos.club) keep them.
  When an owner wants theirs gone, it goes.
- What one says to Dardo on the page has to work: “Open Notes” without Claude, and the words for no, stop and paying as `brain/text/src/answers.rs` has them.
- What stands in Dardo's own windows has the words that they have on a Mac in that language: `brain/language/texts` has them. A page has them from there, word for word: **Allow**, **Quit**, **Open at login**.
- A number comes from [BENCHMARKS.md](../../BENCHMARKS.md), or from the page that `compare.sources` names. Change both together.
