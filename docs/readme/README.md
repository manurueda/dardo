# The README, in every language

[README.md](../../README.md) and the pages beside this one are made. Nobody edits them.

| What | Where |
|---|---|
| Every word, also those inside the pictures | `texts/en.md`, `texts/es.md` and so on: one file for each language |
| What stands where on the page | `page.md`, for all languages |
| How the pictures look | `pictures/`, for all languages |
| The chart of the stars | The branch `stars`, where GitHub draws it again with every star |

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

## The chart of the stars

Nobody has to do anything. [`stars.yml`](../../.github/workflows/stars.yml) runs on GitHub as soon as somebody gives a star, and once an hour.
`stars.sh` draws the chart again, light and dark, and it goes to the branch `stars`, from where all pages take it. In `stars.txt` beside it is an hour and how many, nothing of who gave them.

To see how a change of `src/stars.rs` looks: `docs/readme/stars.sh target/stars`.

## What stands where

`page.md` is Markdown, with these in double braces:

| What `page.md` says | What the page has there |
|---|---|
| `{{list.text}}` | The text of that name. A text may name others. |
| `{{picture NAME WIDTH}}` | The picture, dark or light, as wide as that. A third word names another picture for a phone: `{{picture how 720 howphone}}`. |
| `{{moving NAME WIDTH}}` | A picture that moves, and the one that stands still for whoever wants nothing to move. |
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
