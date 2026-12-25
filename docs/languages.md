# The languages of Dardo

All that Dardo shows and says by itself is in [brain/language/texts](../brain/language/texts): a file for
each language, called by its code, such as `fr.toml` or `pt-BR.toml`. Nobody needs to know how to program
for it, and nothing else has to change: the list of languages in the settings is made from these files.

## To correct a sentence

Look for it in the file of its language and write it another way, between the same marks. The line over it
is the English text that it was made from. What it is for stands over the same name in `en.toml`.

- What is in braces is filled in by Dardo. It stays as it is, wherever your language needs it:
  `up_to_date = "{version}, al día"`. In place of `{drawn_keys}` keys are drawn.
- After a number a word can have more than one form: `seconds.one` and `seconds.other`, and in Polish
  `seconds.few` too. `[language.forms]` at the top of the file says which number has which. `none` is the text
  for where there is nobody and nothing.
- A `"` in a text is written `\"`. A text is on one line, however long it is, and has no "—" in it.
- What macOS has a name for, such as its settings and its keys, is called as macOS calls it.

## To add a language

1. Make a file with its head, as at the top of `es.toml`: what it is called, how it quotes, how it writes a
   list, a day, a time and a number, and which forms a word has after one. What only another one differs in,
   such as `en-GB`, has `belongs_to = "en"`, and in the file only what differs.
2. `cargo run -p dardo-translate -- lacks out fr` writes `out/fr.toml`, with every text that French lacks, what
   it is for and how much room it has. Without a code it does so for every language. `--news 3` asks for no more
   than the news of the last three versions, and `--without learn` for nothing of that table.
3. Write each text between its marks. What stays empty is shown in English, that one text alone.
4. `cargo run -p dardo-translate -- put out` puts them all in their place, and says what is wrong.

When an English text is written another way, `lacks` asks for that one again and shows the old one. The tests of
`dardo-translate` find a name that English has not, something to be filled in that is not there, a form that a
number needs, and a text that is too long where there is no second line.
