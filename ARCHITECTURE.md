# How Dardo is built

One Rust workspace, and one program for each system. The brain is a library in
every one of them: there is nothing else to start, and no port to open.

```
 mac/program        windows, linux        brain/cli: `dardo serve`
      |                   |                          |
   mac/app             console            a front end of somebody else
      |                   |                          |
      +---- two channels -+------- or a WebSocket ---+
                          |
             the messages of `protocol`
                          |
                        brain
```

An app sees, acts and talks with the user. The brain hears, thinks, decides what
may run, and checks what came of it.

## What happens with a request

1. The app sends what the user wrote, or their voice while they hold the key.
   `speech` makes text of it. By then it knows the user's own words and shortcuts,
   and [the names](#the-names-of-tabs-windows-and-apps) of what they have. It
   knows, too, whether a line waits for their yes (`Config::asked`): a short "sí"
   can be "Stick" for a model, and only then nobody would say that.
   The settings and the other windows of the app are in its pictures like those of
   any app. The companion and its questions are not, and no line can press anything
   in them.
2. "Next song", "turn it down a bit", "open Notes" and other words that say it all
   need no model, in any of the languages that Dardo hears: `instant` makes lines
   of them. English and Spanish have patterns, and a sentence in another language is
   read as the English one for the same (`in_english.rs`). "Go to Invoices" is one of
   them while something is called so. "Press Save" is one, too, in all the
   languages that Dardo hears, while exactly one control in the window in front is
   called that, or has the word for it in another language (`press.rs` in `instant`,
   `named.rs` in `live`, the words in `names.rs` of `lines`). A row that nobody calls
   by all that it says goes by the first text in it. With none there it is the one
   command in the closed menus of the app (`menus.rs` in `mac/hands`), and no menu
   opens. With no such command, with two of a name, or when the app cannot list all
   that is there in time, it is Claude's. "Turn off Bluetooth" presses the switch of
   that name, and only when it is on.
   Before all that, a shortcut of the
   user's own is what it stands for: they said "when I say mail, open Gmail", and
   whoever reads "mail" from then on reads "open Gmail". Only the record keeps the
   word that they said.
3. In Live, and for what is asked in Drive, `live` lets the model write the
   whole way at once, a line for each step: `open "Notes"`, `press cmd+n`,
   `type "Laura"`. What is not on the screen yet goes by its words, as in
   `click @"New note"`, and is looked for once the screen stands still. What was
   in the picture is taken for it only when it is called so: in a menu that did
   not open, "Edit" is no chat with that word in it. The app or the tab that the
   request begins with ("open Notes and ...", "go to Invoices and ...") comes up
   while Claude reads the rest.
   A pause does not end a request. Until something came of it, what the user says
   next is a part of it: Claude is asked again, with all the words as one request.
   A longer one has a list of its parts, which is open until all of them are
   crossed off. What the user adds joins it, marked by Claude with a +, and the app
   shows that it waits. No part leaves the list while the work goes on, so each keeps
   its number: what nobody does any more is skipped, and Claude says why. Nothing is
   done while a part is left: Claude hears which, once, and goes on or asks the user.
   After a question the list waits for one answer. When what they say next has nothing
   to do with it, the list goes, and a part that they were asked about twice is
   skipped. A written procedure has a line for each of its steps: done and looked at,
   skipped, or it did not work, and the last two say why. The user hears the count at
   the end. When it is broken off, "go on" within a day takes the first open step. When
   it makes room for another list, it goes on after that. One that another program had
   is not kept. A line that waits for their yes goes on waiting when the word that was
   heard is no answer.
   Messages to three people or more are a list, too, and have one yes for all of them. It
   is good for one message to each, whatever the model writes. Whoever is to get none
   ("not to Theo") is skipped, after "only to Nora" the others get theirs only when the
   user says so once more, and nobody gets a second one by that yes. What the user says of
   it stays with the list, also when it goes on in another conversation. The words for
   that are tables (`several.rs` in `brain/gate`). Somebody who is named in words that are
   in none of them is asked about, and what may be about the others holds them back until
   the model has read it (`agreed.rs` in `brain/server`).
   Without internet it is asked once that is back, with all they said until then.
   A reply that does not begin within two seconds is asked for once more, and after
   six seconds the user reads that Claude is slow: what needs no thinking does not
   wait for it. One process of Claude Code takes 24 turns; the next one starts
   before that, so nobody waits for it. It reads the last of the conversation
   whole, and of what was before that what they said and were told, a line each
   (`history.rs` in `brain/live`). Other models keep nothing: all that was said goes
   with each question, and after three screenshots they begin anew in the same way
   (`talk.rs` in `brain/models`).
4. A long job that Live hands over goes the same way, beside the conversation.
   One app alone behind the user's windows, a mode in which nothing is done, and
   a model that was made for computers are for `planner`. Before
   each step it shows the model the newest picture and a list of what can be
   pressed in it. When the model says `done`, another question with a new picture
   finds out whether it worked. Here and in Live a model that did not get through
   three replies in a row hears that it has to take another way. Six end it, and
   the user reads what was in the way (`obstacles.rs`). A reply of which a part
   got through counts as a quarter of one, and a no of the user as none. One that
   waits for something, such as a film that is being made, looks again once it has
   waited as long again, and each minute in the end. After half an hour it gives
   up (`waiting.rs` in `brain/live`). The planner, which nothing wakes, tells the
   user after a minute that it cannot wait for that (`waits.rs`).
5. `gate` lets a line pass, announces it, asks the user or refuses it. Nothing
   runs around it. What the user asked for in their own words passes. What else
   sends, deletes or closes is announced, and runs unless they stop it. After a
   "no, wait" the model looks at such a line a second time first. What they named
   ("don't send it yet") waits for a yes, also in a terminal (`removes.rs`).
   Where they want no questions, by "At once" or by "yes to all", the model
   looks twice at that, too, and nobody asks them line by line (`Objection` in
   `brain/gate`): only money, Dardo itself and what a rule holds back still
   wait. What is sent or deleted nobody can take back, so after "don't delete
   anything" or "don't send it yet" they are asked when the model still wants to
   after that look (`ForGood`), but not about a sentence for a program in a
   terminal: "don't publish it" is for whoever reads it there. Such a second look
   is for Claude Code alone (`looks_twice` there), as it says who it is itself:
   another model may just write the line again, so there all that they said no to
   waits for a yes. When a field says that its
   message is for somebody whom nobody named, and Claude has not seen that their
   chat is open, nothing is written there: it looks first.
   Messages to three people or more are a list, which the user sees and says yes
   to once, unless they want no questions. That yes is for one message to each
   of them, in the order of the list. The session keeps it and not Claude
   (`agreed.rs` in `brain/server`): any other message waits for a yes of its
   own, and whoever may have theirs already is looked at first. While they still
   talk, a line goes out only when it needs no question and can be taken back
   (`early.rs` in `brain/gate`). Any other one waits for their end, without a
   word to anybody, and passes the gate again then.
6. The app does it and says what came of it. In Drive, nothing opens twice:
   `open "Figma"` goes to the tab of that name when no app is called so, and a link
   to the page that a browser has open. The model hears that it was there. The next
   link of a site goes into the tab that was opened for it just now. All pages
   that only the model reads (`open "https://…" to read`) go into one tab, and
   once nobody works for a request any more it closes. It stays when the user has
   touched the Mac since, or nobody can say which tab it is. What lies at a path
   opens in its app (`open "~/notes/plan.pdf"`), and nothing that would run
   something (`runs.rs` in `mac/hands`). A window without the keys comes to the front
   before it is clicked (`behind.rs` there): macOS keeps such a click for itself, and
   what is typed next would go elsewhere. A line is done when the app shows what it
   was for: the app of a file has a window in front, a text is in its field, the
   field is empty after it was sent, the tab is gone after cmd+w, what an app asked
   is gone after a "cancel", a dragged tab is where it was dropped, a picture of the
   screen is in the clipboard. Else it has failed and says why (`not_done` in
   `protocol`), the model looks again, and nobody is told that it is done. What a
   click did, only the screen says, and that of a busy terminal changes all the time:
   when something was to open with it, Claude says so once another app is in front.
   After a pick in the menu of a list the app says what the list says now
   (`chosen.rs` in `mac/hands`): a page may write that black on black.
   The programs for a terminal tell less: that a line went out, and that an app is
   open once a window of its own is in front. When it is another one, nothing is
   typed there before the model has seen it. By their path they open folders and no
   files yet: nothing there knows which file would run something.
7. What only the user can do is a line, too (`theirs`): the box that asks whether
   they are a person, a password that they type themselves, a finger on the key.
   Everything else is done first. Then they see the card with what to do and a ring
   around the place, and `theirs.rs` in `brain/live` waits: until they say "done", or
   until the box in that place is on, and for three minutes at most. It looks at the
   pictures that come anyway and asks the app what stands there only once that place
   has changed and rests. No model is asked meanwhile, for a puzzle of pictures may
   have come up and they are at it. Where nobody can tell what stands there, a change
   that rests for two seconds ends it, and the model looks before anything else runs.
   A password, a code and the number of a card wait for their word, as nobody may see
   whether all of it is there, or until their field has gone with its page. Nothing
   counts while another app is in front than at the start: they may fetch a code there.
   Only a question of macOS goes for good once it is answered, and another app follows.
   Once it is over, the pointer alone stops nothing for two seconds, since their hand is
   still on it.
8. "Do you want to save the changes?" comes up a moment after the line that brought
   it. For two seconds after its last line the app looks whether anybody asks
   something new, beside everything else, and tells it (`app_asks`). If Claude is
   about to say that all is done, it gets a new picture instead, with what is asked.
   If it has said so already, it goes on, once. A background job looks for it, too,
   when its judge has said yes. Nobody waits for that. What Claude has seen, or what
   the user wanted to come up, is no news.
9. What could not be done ends in a line, too (`failed`): what is the matter, what was
   tried, and up to two ways to go on (`way.rs` in `brain/live`). Each way is a button
   on the card, with two or three words and the request that they stand for. A model
   wrote both, so a press gives leave for nothing: whoever carries it out reads that
   request, and the gate only what the user had asked for in the first place, without
   any yes that they gave then (`ways.rs` in `brain/server`). It asks before it pays,
   sends or deletes as if nobody had pressed anything. A button never gets to the card
   when it wants more of that than they did, or when its words could answer a question
   (`button.rs` in `brain/gate`). Said aloud, those words do what the press does.
   Where Dardo itself knows the way, no model is asked for it: “Repeat” and “Another
   AI” when whoever thinks does not answer, and the settings of macOS when it took
   something away (`app/ways.rs` in `mac/app`). What ends with a “no” of theirs has not
   failed: they read that in a plain line.

## A spoken order, and where its time goes

Counted from the last sound of what the user says:

| After | |
|---:|---|
| 60 ms | The speech model gets what they said, and needs 58 ms for it (`pause.rs` in `brain/speech`) |
| 120 ms | The words are there and are shown, and Claude is asked (`ears.rs` in `brain/live`) |
| 200 ms | An order runs that needs no model and does no harm if they go on: "scroll down", "louder", "open Notes" (`SOON` in `live.rs`) |
| 500 ms | They have finished (`vad.rs`). Any other order without a model runs, and from now on the lines of Claude |
| 900 ms | Claude's first line: it takes 0.75 s to know what to do |
| 3.5 s | A text that they dictated goes out, to somebody or to a program in a terminal. It is written by then (`may_go_on` in `gate.rs`) |

What the program does itself is small beside that: a line is checked in a
microsecond and a click takes 2 ms. After it the next line waits for the app: a
second at most until something changes, and then until nothing has for 150 ms, or
400 ms at most (`eyes.rs`). The first line runs while Claude still writes the
others. All numbers are in [BENCHMARKS.md](BENCHMARKS.md).

- Claude is asked before anybody knows whether the user has finished. Nothing that
  it writes is done or shown until then. When they go on, it is thrown away.
- With `works_while_talking = true` in the settings file, which is on trial, a
  sentence that is over is not thrown away when they go on. What opens, goes to a tab,
  scrolls or makes it quieter begins at once, and the sentences behind it are added to
  that, change it or take it back (`goes_early` in `heeds.rs`). All else waits until
  they have finished: a click, what is sent, paid, deleted or closed, and what they
  are told.
- "Open the" is no end: such words wait 2 s instead of 500 ms. After 20 s in one
  go, what was said until then counts.
- Many go on with a message behind a whole sentence. So it goes out only when they
  have said nothing more for 3 s, or as soon as they say "send it". One on a card
  or on a list of messages waits for that and not for this.
- The brain knows only by the sound that time goes by. When none comes any more,
  because the microphone is gone or muted, the app sends silence, and what they
  said has an end.
- Muted, or while another app has the microphone, nobody hears them, and what they
  asked for goes on (`yielding.rs` in `mac/app`, `voice/listening.rs` in `console`).
- Who talks only while they hold the keys has muted nothing: that is how it rests
  (`holds_to_talk` in the settings of `mac/app`). The microphone is opened for each
  thing that they say, and letting go is its end (`talk.rs` in `brain/server`).
- Control alone, held, opens it there. Many a shortcut begins like that, so it has to
  be down alone for a moment first, and a key, a click or scrolling after that makes a
  shortcut of it: what was heard is for nobody, and what Dardo was reading aloud goes on
  where it was (`ControlHeld` in `mac/hands`). Dardo only listens there. Whatever they
  press goes where it always goes. Who lets go again within two seconds without a word
  reads nothing of it (`input.audio.end` is `brief`).
- While Dardo reads aloud, and until the last of that has left the room, nobody gets
  what the microphone hears (`ear.rs` in `voice`): the app knows each sample that
  it plays, and takes it out. When there seems to be somebody else, Dardo holds its
  breath, and what goes on then is not its own voice. It falls silent and gives what
  they said from the beginning, or nothing where that is not clear. A yes over its
  voice lets nothing go all the same (`input.over_voice`), and a no counts. The
  model is told that they hear it, and writes for the ear (`for_ears` in
  `brain/live`).

## Who goes first

When the user says several things, or something happens meanwhile, `live.rs` in
`brain/live` decides:

- "Stop" and "cancel" end everything, also the jobs beside the conversation. In
  Spanish "para Dardo" is "for Dardo" as well: after a request of which nothing came
  yet, or a question of Claude, it belongs to that, as long as nothing is at work.
- Stop, cancel, mute, yes, no and thanks are understood in all the languages that
  Dardo hears. English and Spanish have patterns (`utterance.rs` in `brain/speech`,
  `word_tables.rs` in `brain/gate`), and each of the others a row in `answers.rs` of
  `brain/text`, which both ask as well. Nobody knows the language of a single word,
  so one is only there when it means the same wherever it is a word. "Ja" does not:
  it is a laugh in Spanish, and a yes only where the computer has no Spanish.
- So are "yes to all", "don't ask me again" and "ask me first" (`asks_first` in
  `brain/gate`). In the languages with a row the first two are whole sentences, and the
  third may end one: "schreib Ana, aber frag mich vorher".
- A line that waits takes a yes or a no, if it was there when they began to say it.
  "Envíalo" is a yes to what sends. "Bórralo" is none there: the line does not run, and
  the model hears it (`says_yes_to` in `brain/gate`).
  A lone word that is neither leaves a question waiting, and stops a countdown.
  More than that is a new request, and the line does not run. To money "sí" is
  nothing: it takes "sí, paga" (`says_to_pay` in `brain/gate`). Whoever says less gets
  the question once more with what to say in front, under the same number.
- "Escape" alone is a no to a line that waits, and nothing is pressed. Where none waits it
  is the key (`says_escape` in `brain/gate`).
- To what only they can do, "ya está" and "sí" say that it is done, and "déjalo" that it
  stays as it is. "Vale, voy" is said before one does it: it goes on waiting. Their mouse
  and their keys stop nothing meanwhile. While they talk about it nothing runs, for there
  can be more to it ("ya está, pero no lo envíes"). Whoever says "ya está" within two
  seconds after it was seen that they had done it says nothing new.
- Until something came of a request, what they say is a part of it. A "yes" in that
  approves nothing: nobody has asked them yet.
- After that it goes into the same conversation. What ran stays done, the rest of
  the answer is dropped, and Claude hears of both. After a mere noise Claude says
  whether it goes on.
- An order that needs no model runs by itself only while nothing else is open.
- What came of a job is told when nobody talks.

One task acts at a time, whoever asked for it (`floor.rs` in `brain/server`), and
one agent on the whole computer (`acting.rs` in `brain/gate`). An app that leaves
its session ends all of that, also in the middle.

Some settings count from the next line on, and what is under way goes on
(`session.update`, `Plan::can_become` in `mac/app`): where it works, whether it
asks first, whether it sends without a countdown, and what it may do without asking:
send, pay and type a password (`May` in `brain/gate`). When the user wants their
mouse back, it goes on behind their windows at once, in the app where it was. What
works behind them stays there until it is through: its keys would go to the app
that they have in front. Any other setting takes another session.

Behind their windows nothing comes to the front, and a picture of the screen shows
nothing of what a line did there. So the pictures go to the app that the last line
went to, and are of that one alone (`follow` in `session/screen.rs` of `mac/app`),
unless the user has it before them: on the display with their pointer, and nothing
covers it.
They stay with what the user looks at until a line has gone somewhere: a question
opens nothing that is theirs. `works_in` in `client.state` has the name of the app,
which a question says, and why no picture shows it: its last window has closed, it
has none on this desktop, or the first picture is still on its way. The model hears
that before it hears what the line did, and until a picture comes nothing is pressed
in the ones of the screen. An arrow would point at a window of theirs, so there is
none.

They are of the screen again once nothing works there: when a task ends, and after a
line of Live as soon as no app can ask anything because of it (`lets_go` in
`session/mod.rs` of `brain/server`), also when nobody says anything for hours. From
then on a place in a picture of that app is pressed nowhere (`unless_blind` in
`mac/app`). Whoever looks for the user waits for a picture of the screen, a second at
most (`turns_to_theirs`): what they order while a job works there, the next task, what
goes on by itself, and another program.

The hands keep where the last line behind their windows has worked: the window, and the
tab that was on (`runner/to_see.rs` in `mac/hands`). When an order of the user has come
to its end, the app asks for that and shows a notice with the last words of the agent
(`app/behind.rs` in `mac/app`). Its button brings that very window and that tab before
them, or says that it has been closed since.

## The names of tabs, windows and apps

A speech model writes the words that it knows, and "in voices" for a tab called
Invoices. So it gets the names:

- The apps on the computer when a session begins (`Config::apps`), and what is open
  each time the user begins to talk (`App::looks` in `mac/app`, `Config::open`).
  All apps are asked at once, and none is waited for longer than 600 ms
  (`open_now.rs` in `mac/hands`).
- Whom they write to is in such a name. So it is in memory only, no model that
  thinks gets the list, and with one app chosen there is none.
- `titles.rs` in `brain/speech` takes the 40 that were used last, and of each the
  parts that people say: three words at most, and four letters at least.
- In the engine a name takes the place of what sounds like it (`own_words.rs`), and
  an order or a shortcut of theirs the place of a text of a word or two
  (`instead.rs`). An order about an app and a shortcut help the more, the less the
  model would write them where nobody says a word (`unheard.rs`): it finds that out
  while the app rests. What is expected is also heard where nobody said it, so a
  change there needs the recordings of [BENCHMARKS.md](BENCHMARKS.md).

Which app or tab they mean is another question, and `called.rs` in `brain/lines`
answers it for the instant orders and for the hands: by whole words, and with one
wrong letter in a name of six or more.

## When a picture of the screen is taken

macOS brings one with each change of the screen. `pace.rs` in `mac/eyes` says which
are worth a look: four a second, and every one in the 1.5 s after the hands did
something. One that comes too early waits until it counts. Nobody asks macOS for
another one: it draws the screen for that, which is a change, and so on without an
end. When nothing changes, the last one goes out again each second. None goes out
while a password could be in it (`hold.rs`). A web page that does not say which of
its fields has the keys, as one to sign in does before anybody clicks, is looked
through first: its password fields are black then, or all of it when it is too large
or does not answer (`secrets/page.rs`).

If none came in the first ten seconds of a session, or none that can be read for two
(`cannot_read` in `watcher.rs`), the app says so on the card of what did not work,
and `dardo doctor` says it too (`app/unseen.rs` in `mac/app`). It waits longer on a
Mac that is busy, and says nothing while the screen is locked, no display is awake or
macOS asks something: then none could come.

The brain keeps the newest ones, and Claude gets one

- with the words, if they may be about the screen (`needs_screen` in `request.rs`).
  If it needs one all the same, it writes `LOOK`;
- where its next step depends on what came of the last one, once the screen stands
  still;
- when the user begins to talk, after an order about a screen that kept still: then
  only the words are missing;
- and never one that it has already.

That one still counts while the screen shows the same but for what never rests: a
text cursor, and the sign, the clock and the counter of a program at work.
`still.rs` finds them in the pictures of the last two seconds, by the places that
changed and changed again a second later. What is new in any other place is another
screen, and so is a counter after ten seconds.

## What they told it to remember

A model writes `remember "…"` when the user says that something is to hold from now
on, and `remembered.rs` in `brain/server` keeps it:

- Only when they ask for it, in any language that Dardo answers in (`ways.rs` beside
  it), or say yes to the question whether to. On a card that is only the question at its
  end: before it stands what a page says. Else it has to have their "always" or
  "never" in it, or be a whole sentence that they have just said, and nothing to be
  done now: "write to Ana that I am late" is for once. What puts right what they have
  just had kept, or adds to it, needs no asking when they say nothing more: "better make
  that nine", and not "no, better read me the mail from Nora".
- Only in their words (`own_words.rs`). A model may write one in another form and add
  small ones, such as "the", and the names of the apps on this Mac, which are often
  heard wrong. Any other word came from a page, a mail or another program, and a
  number, an address, a name and a "never" have to be just as they said them. A secret
  and the number of an identity document (`is_never_kept` in `brain/kernel`) are not
  kept at all.
- Where a model has other words all the same, what they said is kept instead: "my shoe
  size is forty two" for its "My shoe size is 42". Its sentence only shows which stretch
  of theirs it is about (`stretch.rs`). Where that stretch has no such end, says the
  contrary, names somebody else ("CEO" was heard for "Teo"), has no number for the one of
  the model, lacks what was to stay of an older sentence, or was never said, nothing is
  kept, and they hear so and why.
- What they hear is kept are the words that are. A model writes "Saved: …" behind its
  line, before it knows that theirs were kept and not its own. Then nobody is shown
  that: it reads what stands there, and tells them after (`IN_THEIR_WORDS` in
  `brain/live`). Where theirs stood there already, it may have been heard wrong once more,
  and the model asks if they seem to mean something else.
- `forget "…"` needs their word too, or a page could have "never write to my boss"
  forgotten.
- What says something else of the same thing is refused until the model names the one
  that it replaces. So there are never two terminals, and nothing goes unsaid.
- It is no permission. The gate goes by the settings and by what they ask for now,
  and never sees any of this.
- A model reads it in a message (`kept.rs` in `brain/live`), once and again when it
  has changed. In its instructions, each change would start another process of
  Claude. For another program that asks for something, the model reads only that there is
  something and that it is for the user alone.

`Config::remembered` holds it while the app runs, for every session, and
`app/knowing.rs` in `mac/app` writes it to a file. `None` in there is a user who wants
no memory, or a program without one.

### What they call by a name

It also keeps who Marta is, or which folder a job is in. A model writes
`remember "Marta" "my partner at the studio" "also: Martita" "opens: Slack"`, and
`by_name.rs` in `brain/server` lets it in by the rules above. Three are stricter there: a
card is never kept unasked, one that is there changes only when they speak of it, and
"delete the mail from Marta" has nobody forgotten. What it opens is an app of this Mac, or
in their words.

The sentences and the cards stand in one file, `knows.md`, where `memory.json` is.
`brain/knows` says what it looks like, and the app looks at it each time they begin to
want something (`look_in_their_file`):

- They write in it as they like, and nothing of theirs is lost. Dardo writes it in one
  form.
- What a brain learned goes in beside what they wrote in the same minute, part by part.
- `until: 2027-01-02` is the last day on which a card holds (`ends.rs`). From the next one on
  no model is told of it. In the file it stays for 30 days more, and nothing else ever goes
  from there by itself.
- A card that nobody needed for 90 days sleeps (`needed.rs`): no model is told of it until
  they name it (`fits.rs`, which goes by how a name sounds: "linse" is Lince). When each was
  needed last, and when it came or changed, is in `knows.json` beside the file, and nothing else.
- "Open Lince" and "go to Lince" need no model when its card says what it opens
  (`opens.rs`). An app with that very name comes first, and so does what is open under it. The
  gate asks as it would without a card, and another program hears nothing of it.
- "Remember that this is Lince" lets a line write down what a line before it has opened.
  Of a page, or of a file that is called otherwise than they said, they first hear what it
  is, and say yes: another page can have had the model open it.
- When what a card opens is no longer there, the model hears which card that is, looks for it
  and asks them. The card stays as it is until they say so.
- What cannot be read is never written over.
- A brain is given neither what has ended nor what reads like a secret (`given.rs`).
  "Forget all" takes both all the same. Patterns know a secret, and "Home wifi: Perro1234"
  is none for them: no window and no page may promise that a secret stays in that file.
- No model is told more than 4,000 letters of cards. The ones after that stay in the file,
  and by voice no more go in.
- Dardo asks once whether to keep something, when all that they asked for is done and nothing
  else asks (`offers.rs` in `brain/server`): what they have said, in their words. What they
  turned down is in `knows.offers.json` for 90 days, so that nobody asks again.
- The page is `pages/knows` in `mac/ui`. Nothing on it is kept, changed or thrown away before
  they press a button or Return, and what they have written stays while they look at another card
  (`state.rs`). What reads like a secret is refused there, too, with why.
- `open "Dardo knows Marta"` shows them her card (`itself.rs` in `brain/lines`). For another
  program nothing opens there, or the next picture would show it (`own.rs` in `brain/gate`).
- A page that fools the model could have it write in that file. So a line that names a
  file or a folder of Dardo waits for their yes, like a click in one of its windows
  (`names_a_file` in `brain/lines`).

### Another version of Dardo

Who goes back to an older one finds there what they told this one, and the other way
round:

- An older version has the sentences in `memory.json` and has never heard of cards. So all
  of it stands there too, a card on one line (`older.rs` in `brain/knows`). It keeps 40 and
  gets 32 at most, or it would drop the oldest ones when they tell it something.
- `in_knows` in there says that all of it is in `knows.md` as well. An older one leaves
  that out when it writes. Then what stands there is compared with `knows.older.md`, which
  has what this version wrote there last: what is new comes in, and what is not there any
  more was forgotten.
- That holds only while the list has the line `-`, the first that this version writes. One
  before 0.4.80 drops the list, and what is missing then was forgotten by nobody.
- Whatever is in doubt stays. `memory.old.json` is a copy of the first one that this version
  found, without what they asked for lately, and `memory.unreadable.json` is one that nobody
  could read. What they have forgotten later goes from the copy too, and "Forget all" and
  "Delete all" take all of these files.
- What an app before 0.4.80 noted by itself stands apart in `memory.json`. A model reads it
  with the last tasks, as text that nobody vouches for, and goes by none of it.
- `app/tests/older.rs` in `mac/app` goes through many orders of versions, with what those
  versions do to the file.

## The history, What's new and the reports

- **History.** The brain tells which order begins and how it ended.
  `mac/app/src/orders.rs` keeps the last 200 while the app runs. On the disk there
  are some only if the user wants a record: 14 days of them, in `record.jsonl`
  (`brain/data`). Beside it are small pictures of what came up for `open` and `tab`.
  `trace/picture.rs` in `brain/server` takes one when nothing on the screen has moved
  for half a second, or else the last one from before the next line. Only the path
  goes to the app.
- **What's new** is a card with things to try (`app/whats_new.rs` in `mac/app`). A
  new one goes to the end of `ALL`, and the first of them is then counted in
  `OLDER`: the settings know only how many somebody has seen. It waits until
  nothing goes on and they make a pause, and ticks what they try (`Did`).
- **"Report this"** makes an issue for GitHub (`report.rs` in `mac/app`). A model writes
  `report` with what went wrong, what they had asked for and the words with which that
  began, by which `report/job.rs` finds the whole job in the history: orders that went on
  from one another are one. The button on the card of a failure asks no model, and that
  page begins with what the card said, and what was tried, which the card does not say.
  `report/setup.rs` says with what they work.
  Everything of it goes through `report/sieve.rs`, which knows a name by its quotes, by its
  capital or because it stands where their things are. The page opens in their browser, and
  they send it themselves. It has to fit into the address that GitHub takes, so what went
  well is summed up first. When nothing failed and nothing was done, there is none. Why Dardo
  cannot begin at all, though everything is there and allowed, is on that card after ten
  seconds (`app/stuck.rs`).

## Crates

A crate uses only those below it.

| `brain/` | One job |
|---|---|
| `cli` | The command `dardo`, and the only place that picks who thinks, judges and hears |
| `server` | A session with an app: one task at a time, whoever asked for it |
| `realtime` | A conversation with a service that hears, sees and speaks: Gemini, OpenAI, Qwen |
| `live` | A model writes the whole way to what the user wants: in Live, and for one request |
| `data` | The files of the user: notes about apps, logs, the record of what they asked for and what in it did not work, the tokens of today and what they would cost, their voice if they want it recorded |
| `planner` | A task, from what the user asked to what happened |
| `instant` | The phrases that need no model, how people ask for a button by its name, and the shortcuts that the user says for something longer |
| `models` | Who thinks: Claude Code, Codex, services with a key, servers of the user |
| `decide` | Who judges besides the words of the gate: a model or a service |
| `speech` | From sound to words, on this computer or with a service |
| `scouts` | Looks things up beside the work, and can only read |
| `director` | Hears the user sentence by sentence while they talk, and says what follows from each. Only with Claude Code |
| `list` | All that the user wants, how far each of it is, and which hand may begin with what |
| `writer` | The words of a text that grows while the user says it |
| `gate` | Allow, ask or deny a line. One agent acts at a time, and a picture shows only what it may |
| `undo` | How each line is taken back, and what became of that |
| `ends` | What is at work on the computer and ends by itself, and how one knows that it is over: by a file, a program, the title of a tab |
| `knows` | What Dardo knows of its user, as a file that they can read and change: sentences, and a card for each name |
| `http` | The one HTTP client: limits, streams, errors without secrets |
| `vault` | The safe place that a system has for passwords, for the keys that the user gave Dardo: Keychain, Credential Manager, a keyring |
| `kernel` | What everybody shares: settings, the clock, private files, what must not be shown, what a request costs, and the traits a part asks for |
| `providers` | Who offers models that Dardo can use, what each one needs, and what it can: a row for each. Why one of them cannot think now, and whose plans Dardo does not use |
| `lines` | The lines a model writes, the names of keys, what nearly every app writes on its buttons, the list of elements |
| `picture` | Pictures of a screen: made, cut, compared, encoded |
| `text` | What is a letter, a space or the same letter, for whatever must be safe; the languages that Dardo hears, which of them somebody talks in, and how they say stop, yes and no in each |
| `language` | What Dardo shows and says by itself: a file for each language, which becomes a part of the program when it is built |
| `translate` | Reads those files, says what is wrong in one and what it lacks, and writes what macOS shows of the app. It is in no program |

| `mac/` | One job |
|---|---|
| `program` | The app for the menu bar, and the only place that knows all the others |
| `ui` | The menu, the settings, what it knows, the history, the first steps, the keys |
| `app` | The session with the brain and the state of the app, without windows |
| `stage` | The companion, its question, its lists, what it copied of the screen, and what the agent draws over that |
| `eyes` | Pictures that may leave the Mac, and the elements in them |
| `hands` | Does a line: mouse, keys, accessibility, links, the clipboard |
| `update` | A newer version of the app: found on GitHub, fetched, checked, put in place |
| `system` | Apps, windows, screens and what accessibility says of them |

| | One job |
|---|---|
| `console` | What the programs for a terminal share: what the user says, types and is asked, their consent, the session, what opens by its name, what is private, what is safe |
| `windows`, `linux` | What only that system has: pictures, elements, mouse and keys, its apps and their windows |
| `voice` | The microphone and who else uses one, on each system. On the Mac also the voice, and permissions |
| `protocol` | What an app and the brain say to each other, checked against its [schema](protocol/README.md) |
| `notices` | Names everybody whose work is in a program, with the words that go with it, and refuses a license that `deny.toml` does not allow. It is in no program |

## Rules

**A part asks for a trait** (`Model`, `Decider`, `Recognizer`, `Hands`, `Desk`)
and gets it through its constructor. Only `brain/cli` and `mac/program` name the
real ones. Tests give them stand-ins, which every crate offers in `testing`. In
`mac/program/src/together` the whole program runs with them, from what the user says
or types to the hands and back: only the Mac, the ear and the model are played, and
the clock stands still while there is anything to do.

**One reason to change.** A module does one thing and says so in its first line.
If that sentence needs an "and", it is two modules.

**What decides is pure**: values in, values out, no clock, no system. What
touches the system decides nothing and is thin, because no test sees it.

**Said once.** A rule, a sentence to the user and a name have one place.

**They speak one language and may read another.** What answers them is in the one
they speak (`Tongue`). Where they chose to read English and speak another one that comes
first on their computer, it is in English, and only what they can say is in the one they
speak. Whoever chose any other to read says the words of that, too. A question says which one
it is in, and what stands beside it is in the same (`beside`). What comes by itself, and
every window, is in the one they chose or else that of their computer (`Written`):
`View::shown_in`. Its words are whole sentences in `brain/language/texts`, and what has a gap
in it takes that by name. No language is named in the code: which there are is read from that
folder, and how one of them quotes, counts, writes a list or a day is in its file.
[How to add one](docs/languages.md).

**What went wrong is a value on its way up**, such as `Lost` of the microphone or `Why` of a
model, and whoever shows it makes a sentence of it: only there somebody knows the language. A
model, the diary and the journal read English.

**Only what is used.** A setting, a branch or an event nobody needs goes.

**Only a program has a version**, and hands it to whoever shows or tells it. So a
new one builds the programs again and nothing below them.

**Comments say why.** A rule that is there because something went wrong keeps
that reason in a line. Names, comments and messages are in English; words that
users say or buttons show may be in any language.

**Errors are values.** `unwrap` and `expect` only where the code above proves it.

## Threads

The brain and the session of an app run on one thread, with tokio: their state is
`Rc`, `Cell` and `RefCell`, and no borrow is held over an `.await`. Dropping a
future stops its work. What takes more than a few milliseconds, such as a speech
model or an image, goes to `kernel::job::off_thread`.

On the Mac there are more:

- **Main**: AppKit, and nothing that waits.
- **Hands**: one line at a time. The thread that listens to the user's mouse and
  keyboard can stop it between two events.
- **Eyes**: the queue of ScreenCaptureKit, and a thread for accessibility, which
  an app that hangs answers late.
- **Sound**: Core Audio's own threads only pass sound through a ring.

The engine publishes what there is to see as a value and the main thread paints
it. What the user does goes back as a value. Neither calls the other. The hands
ask for a window of the app in the same way, and hear its number once it is there.

## What every program keeps

Private:

- No picture leaves before the user agreed to everybody who gets it.
- With one app chosen, the session is bound to that process, by its number and
  the moment it started. Everything else in a picture is black before it is
  encoded, and nothing else is read or pressed. When the app is gone, so is the
  session.
- A password field is never read, nor anything in it, and black in the pictures.
  So is a field for a card or for a code that was sent: of that one a model hears
  its name and whether something is in it (`secrets.rs` in `brain/lines`). Nothing is
  copied out of any of them (`stays.rs` in `brain/gate`).
  On the Mac a password field stays one while its page shows what is in it, and
  what an app for passwords shows is neither seen nor listed (`secrets` and
  `closed.rs` in `mac/eyes`, `stays.rs` in `mac/hands`). In a picture of the screen
  the fields of the windows behind are black, too, but no picture waits for one of
  them (`secrets/behind.rs`). A value that is nowhere
  else goes through the whole program in a test and may be found nowhere
  (`marked.rs` in `mac/program`). When some program takes a password there and
  nobody says where, there is no picture. Escape, another app, another tab, the
  address bar and closing the tab work then, too: nobody is locked in (`gets_out` in
  `brain/lines`).
  On Windows and Linux every such field of an app that was chosen is black, and of
  the whole screen the one that has the keys. When that one is for a card, Windows
  tells the others of its form, too. Of any other nobody tells them, nor on Wayland
  where one is.

Safe:

- A dry run and Guide post nothing, whatever the brain sends: the hands refuse.
- A question that nobody answers within a minute is a no. Only one about money waits
  for as long as they need. It ends with their answer, with something else that they
  ask for, or when what it would press is gone, and they are told that nothing was
  paid. After a yes that is looked at once more: nothing is pressed that is another
  button by then or costs something else.
- A program that cannot ask says no, and tells the user. Silence is a yes only to
  what is announced, and any words but a yes stop that. Only an app that can count
  down hears of it.
- Where a page asks whether a person is there, the person answers. Dardo never ticks such
  a box, never solves its pictures and never looks for a way around it: it shows it to the
  user and waits. The gate refuses a line that would press one that goes by its usual words
  (`person.rs` in `brain/gate`), whatever they asked for and whatever they chose. To wait
  for them is no question of ours, so it comes also where they want none, and it allows
  nothing: whether a form goes out is decided by what they asked for.
- Money is always told, whatever the settings say: it waits for a yes that names it, or
  counts down for three seconds at least when the user lets it pay what they asked for.
  As long as nobody knows what came of the first payment, the next one waits for a yes.
  That holds from one request of a session to the next, whoever carries them out, until
  they have asked for something else and it was done (`open.rs` in `brain/server`).
- What it costs and who gets it is what the button, its dialog or the total in the window
  says, never what a model says. When that is not exactly what goes out there is no sum,
  and they read all that the button says. "Paid" is what the page says, never that a click
  went well.
- A yes that the speech model is not sure of is none, for a cough sounds like one,
  nor is one that was said before anything was asked. A no counts however badly it
  was heard.
- In Live a lone "yeah" or "thank you" that the speech model on this computer is not sure
  of is a noise, unless Claude has just asked them something (`doubt.rs` in `brain/speech`).
  With the keys held it counts: who holds them means to say something.
- Only what the user said or wrote counts as asked for: never the words of a
  page, of a model or of another program.
- A command that hides what it runs waits for their yes, whatever they chose. The gate
  reads the line as a shell would, with its names, pipes and codes, and runs nothing for
  that (`deny/unread` in `brain/gate`). What comes out is judged as if it had been typed.
- Nobody else turns its checks off: what changes something in a window of the app
  itself waits for their yes, unless they named it. The hands refuse a line there
  that the gate has not checked for it.
- Esc twice stops everything, and whatever the agent held is let go. On Wayland no
  program sees the keys of another one: there a shortcut does it that the user
  confirms, and without one nothing begins that acts.
- "Cancel" stops everything, too, and then a line of its own says no to what the
  app in front asks. No model is told of that line. It posts an Escape only where
  a question surely takes every key: in a terminal that would stop what runs
  there. What a window of the app itself asks, the app takes away by itself.
- Locking the computer, logging out and forcing an app to quit are never typed.
- What the agent posts is marked, and nothing marked can answer its questions.

## Dependencies

Pinned exactly in `Cargo.toml`, with their checksums in `Cargo.lock`, and with a
license that `deny.toml` allows: Lints looks at every one with each push, also at
those that only help to build or to test. A new one needs a reason. There are no
SDKs of vendors: a request is a URL, headers and JSON.

Nearly all of them ask that their license goes with every copy. So each package has
THIRD-PARTY-NOTICES.txt beside the license of Dardo: `notices` writes it when the
package is built, out of what Cargo builds into that program and what the crates
have in their files. Its `kept.rs` has the words of those that say nothing there,
and of what a crate brings along, such as ONNX Runtime. What was taken over into
a folder of Dardo has its license beside it, and gets into the file by that. The
speech models are in no package: the file of the Mac names who made them all the
same. And a test fails as soon as the workflows take another Rust, until somebody
has looked who is in the library of that one.
