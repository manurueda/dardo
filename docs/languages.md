# The languages of Dardo

All that Dardo shows and says by itself is in [brain/language/texts](../brain/language/texts): a file for
each language, called by its code, such as `fr.toml` or `pt-BR.toml`. Nobody needs to know how to program
for it: the list of languages in the settings is made from these files.

## To correct a sentence

Look for it in the file of its language and write it another way, between the same marks. The line over it
is the English text that it was made from. What it is for stands over the same name in `en.toml`.

- What is in braces is filled in by Dardo. It stays as it is, wherever your language needs it:
  `up_to_date = "{version}, al día"`. In place of `{drawn_keys}` keys are drawn. Where two things are drawn, as in
  "Say {drawn_yes} or {drawn_cancel}", they stay in this order.
- After a number a word can have more than one form: `seconds.one` and `seconds.other`, and in Polish
  `seconds.few` too. `[language.forms]` at the top of the file says which number has which. `none` is the text
  for where there is nobody and nothing. `{count}` can be in any of them, or in none: "a second" needs no 1.
  Where English has `other` alone, nothing changes with the number, and one text is enough for you too. When your
  language does change there, add the form: `today.one = "hasta la {time}"` in Spanish, for one o'clock.
- A `"` in a text is written `\"`. A text is on one line, however long it is, and has no "—" in it.
- What macOS has a name for, such as its settings and its keys, is called as macOS calls it.
- What one can say to Dardo is an order that it has to understand, in the quotes of your language. It
  understands [fourteen](REFERENCE.md#in-fourteen-languages). In those, write what somebody says there. In every
  other one the order stays in English, or in Spanish where people speak that too, as they do Catalan: nobody
  would understand it in yours.
- `[macos]` is what macOS itself says, in a small window of its own, when Dardo asks for the microphone or the
  screen. The shorter, the better.

## What one can say

Under `[learn]` are the things that one can say to Dardo, by their kinds, in the order in which one needs them.
Each is one sentence. It begins with `says`, what one says for it, and goes on with `first`, where or when it
helps, and with `does`, what comes of it:

```toml
# It asks whether to pay, and this is the answer that pays.
yes_pay.says = "Yes, pay"
yes_pay.first = "when it asks whether to pay"
yes_pay.does = "only this pays, not a yes alone"
```

One reads “Yes, pay” when it asks whether to pay: only this pays, not a yes alone. How a language puts the three
together stands under `[learn.sentence]`. So `first` and `does` begin small, unless with a name. A thing without
`says` is so by itself, nobody has to ask for it, and its sentence begins with the other two.

The note over it is the order that it stands for. In a language that Dardo understands, `says` is what somebody
really says there for that order, and not the English sentence word by word. Many of them Dardo knows without a
model, and a test of `dardo-instant` holds that it knows them as they stand there.

The names of the kinds are short, a word or two: they stand on a tile and in a narrow list, and one test holds that
they have room there.

A thing that is new in a version stands once more under `[news]`, by its name alone, so nobody writes it twice:
`new.remember.remember = true`. A version that brings nothing to say or to press has no news.

## To add a language

1. Make a file with its head, as at the top of `es.toml`: what it is called, how it quotes, how it writes a
   list, a day, a time and a number, how one sentence follows another, and which forms a word has after a
   number. `also` are the codes of those who read this one for want of their own. A variant, such as `en-GB`, has
   `belongs_to = "en"`, and in its file only what differs. All of it is as macOS writes it. Some say more there:
   - `is_from_right = true`, as Arabic: whatever is filled into a text then keeps its own direction.
     Begin a line with a word in your letters, not with “Dardo”: the first letter says from which side it runs.
   - `nouns_are_capital = true`, as German: its keys have their capital too.
   - `other_and`, for "and" before some letters. `between` and `and_of_three`, for a list of three or more.
   - A name in `halves` for each of the 24 hours, where one says "noon" and "night".
2. `cargo run -p dardo-translate -- lacks out fr` writes `out/fr.toml`, with every text that French lacks, what
   it is for and how much room it has. Without a code it does so for every language. `--news 3` asks for no more
   than the news of the last three versions, and `--without learn` for nothing of that table.
3. Write each text between its marks. What stays empty is shown in English, that one text alone.
4. `cargo run -p dardo-translate -- put out` puts them all in their place, and says what is wrong.
   `cargo run -p dardo-readme` then writes the new number of languages into the README.

When an English text is written another way, `lacks` asks for that one again and shows the old one. The tests of
`dardo-translate` find a name that English has not, something to be filled in that is not there, a form that a
number needs, and a text that is too long where there is no second line.

## A new text in the code

It gets a name in `en.toml`, with a note over it where the text alone does not say what it is for, and the code
has it by that name: `texts.window.quit`, `texts.window.updating(version)`. It is a whole sentence. Never put one
together from pieces, for each language orders them its own way. `one`, `other`, `none` and the like are forms of
a text, and no name. `cargo run -p dardo-translate -- put` then writes the files of the others anew, and `lacks`
says who has not got it yet. No release is made before every language has it: `cargo run -p dardo-translate --
release` looks, and lets only `learn` and older news wait. Over a text that nobody can read yet, such as one of a
page that is still to come, put a note that begins with “Not yet:”, and no language is asked for it.
