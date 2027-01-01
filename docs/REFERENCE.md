# Dardo: the reference

What the [README](../README.md) has no room for. How to install Dardo is there, and
[which model it needs](models.md) has a page of its own.

- [Settings](#settings)
- [What you can say](#what-you-can-say)
- [Privacy, in detail](#privacy-in-detail)
- [What waits for your yes](#what-waits-for-your-yes)
- [Other programs](#other-programs)
- [Windows and Linux](#windows-and-linux)
- [Development](#development)

## Settings

| If you want to | do this |
|---|---|
| mute it, or unmute it | Control twice, in any app, or the switch in the menu. What it is doing goes on to its end. “Mute” and “deja de escuchar” work, too, and end that as well |
| say one thing while it is muted | Control twice, and keep it down the second time while you talk |
| have it listen only while you hold the keys | Choose **Hold ⌃ to talk**, under **Voice** in the settings, or **Around people** when the first window asks where you use it. The microphone is closed until you hold Control, also on a call and after a restart, and what you said counts as soon as you let go. With another key, a click or the wheel it is a shortcut, as always, and nothing you said counts |
| stop whatever it does | Esc twice, or say “stop” |
| hear what it answers | Turn on **Speak out loud**, under **Voice**, and choose the voice and how fast it speaks. It uses the voices of your Mac, and reads the answer and what it asks you, but no password, card or code. It is silent while you have muted it, on a call, behind a locked screen, while VoiceOver is on, which says all of it itself, and as soon as you speak. When your headphones go off, it does not say the rest to the whole room. A “yes” counts once the question is over |
| go on with your own mouse and keyboard meanwhile | Turn on **Let me use my Mac while it works**, under **General** in the settings, or say “work behind my windows”. The icon in the menu bar has a small window then. When something is done there, a notice says so, and **See it** brings it to the front. A few apps ignore clicks while they are behind, and many ignore a drag. The window that it works in can come up over the others of the same app |
| be asked before it sends, deletes or closes | Choose **Ask me** in place of **Count down**, under **Before it acts**, or say “ask me first” |
| have more than three seconds to cancel | **Seconds to cancel**, at the same place, goes from 1 to 10 |
| have no countdown and no questions | Choose **At once** there. Then there is no time to say no, except to money, and only [a few things](#whatever-you-choose) still ask |
| be asked no more about what it is doing now | “Yes to all”, or “don’t ask me again” |
| be asked each time before it sends something | Turn off **Send messages** there |
| let it pay what you ask it to pay | Turn on **Pay** there. You still have at least three seconds to say “cancel” |
| let it type a password that you tell it | Turn on **Type passwords** there |
| have another AI think | Press its key at the top of **General**. What it lacks is asked for under the keys: that you sign in, a key or an address. Whoever thought before goes on until that one has answered. Those without a key of their own are behind **Others** |
| have a larger model think, or have it think more | **Model and effort**, under those keys. It holds from your next order on, and each AI keeps what you chose for it. More effort takes longer and uses more of your plan. “(recommended)” stands beside what was [measured](models.md) |
| have its windows in another language | **Language**, under **General**. Until you choose, they are as your Mac is. If it is one of the [fourteen](#in-fourteen-languages), Dardo expects you to speak it, too |
| see its arrow only when it has something to say | Turn off **Show the arrow beside my mouse** there |
| leave it out of your screenshots | Turn off **Show Dardo in screenshots and recordings**, under **Privacy**. Some older recorders still show it, and on macOS 15 so does a film made with Shift, Command and 5 |
| see how much of your Claude plan is used | Turn on **Show my Claude usage in the menu bar**, under **General**. The number beside the icon is of the limit that ends first, of the week or of five hours. Rest the pointer on it, and it says which one that is and until when. The menu shows it on a bar, with when it renews |
| see which of your Claude accounts pays | Open the menu: its address is beside the sign of Claude. Sign in to Claude Code with another one, and once that one is there, it pays for what you ask next |
| have no updates | Write `updates = false` in `~/.config/dardo/config.toml` |
| see, change or delete one thing that it knows | Open it under **What it knows**, in its window, or ask: “what do you know about Marta?” |
| delete all that it knows about you | **Delete all**, at the bottom of the history. Your list, **My words** and your shortcuts stay: you wrote those, and you take them away where they are |

### Its window

It has a list of pages at the left: the settings, what it knows, the history, what you can say, and what
each version brought. Some of them open by their names, like an app: “open Dardo's settings”,
“abre el historial de Dardo”, “open my words in Dardo”. So does “the Dardo menu”.
Dardo sees them, too, and changes a setting when you name it: “turn off Live in Dardo”.

### What its arrow, its history and its cards tell you

- **The arrow** is lit while it hears you and gray while it does not. A light runs through
  it while it thinks. The first time that you see each, it says beside it what that means. When it
  listens only while you hold the keys, it has its colors and no light until you do.
- **On a call** it hears nothing as long as another app uses the microphone, and says so.
  Afterwards it listens again by itself, or at once with Control twice.
- **A MacBook with its lid closed** turns its own microphone off. Then Dardo needs another one,
  such as that of a headset. The menu says so and lists them.
- **Without internet** the arrow is red, with a small sign beside it. Dardo still hears you
  and does what needs no thinking. The rest waits until the internet is back. When Claude is
  slow to answer, it says that it heard you, and what you say meanwhile is added.
- **The history** is in the settings, under **Yours**: the last 200, by day, with what was done for each, how long
  it took, and why it did not work or what it asked you. When the last one did not work, it is in
  the menu too, and a click opens it there. **Copy** gives you that as text. It begins empty
  when the app starts, unless you let it keep what you ask. Then it also has small pictures of
  what it opened.
- **A card** says what is the matter when something did not work, and offers up to two ways to go
  on, such as “Another file” or “Repeat”. Press one, or say it. Either way Dardo asks you before the
  same things as the first time, and if something was sent, deleted or paid by then, before all that
  it can ask about. The flag reports it, with what Dardo had tried, and the red sign takes the card
  away. It also comes when Dardo itself cannot begin, and goes away once it can.
  When you say no to a question nothing went wrong, so there is a line and no card.
- **What's new** in a newer version is in the middle of the screen once you pause: a few things,
  and what to say to try each. What you have tried is crossed off, and after a minute all of it
  goes. “What's new?” brings it back.
- **Other keys** to mute it, or to hold while you talk, can be picked in the menu.
- **Esc twice** mutes the microphone when nothing runs and you are talking, as on the phone.
  Twice again unmutes it. When it listens only while you hold the keys, there is nothing to mute:
  it stops what runs, and that is all.
- **“Cancel”** stops everything, too, and answers no to a question of the app in front of you,
  such as whether a tab may close. If there was something to stop, a question with a text field
  in it stays open. Say “cancel” again, and it closes.

## What you can say

These need no Claude, and run a fifth of a second to half a second after your last word:

| You say | What it does |
|---|---|
| “open Figma” | Opens the app, or goes to it, or to the tab that has it |
| “go to the budget tab” | Finds that tab in your browser or terminal |
| “go to the third tab”, “the last tab” | Goes to that one, with your browser or a terminal in front. In a terminal “go to the third” is enough |
| “scroll down”, “a bit further up” | Scrolls the page in front of you |
| “press Save” | Presses the button that is called so. What is in a menu works as well, and the menu stays closed: “press Export as PDF” |
| “turn off Bluetooth” | Presses that switch when you see it on the screen, and leaves it alone when it is off already |
| “type I'll be late and send it” | Types it where you are, and sends it |
| “take a screenshot” | Saves one, as macOS does, with nothing of Dardo over it |
| “copy the screen” | Puts a picture of it in the clipboard, and shows you that for a moment |
| “next song”, “louder”, “undo”, “close this tab” | Just that |

For everything else Claude reads your words and, where it matters, looks at your screen.
Two of the tasks it was tested with: “Go to Account, put Marta Ruiz in the name and press
Save”, and “Answer Pablo: see you on Thursday at two. And send it”.

### In fourteen languages

Dardo hears English, Spanish, French, German, Italian, Portuguese, Dutch, Polish, Greek, Arabic,
Vietnamese, Chinese, Japanese and Korean, and answers in the one that you speak. What is in the
table needs no Claude in any of them, whichever one the app is in. Only two things take a moment
longer outside English and Spanish: “type …”, and an app whose name you say in another alphabet
than it has.

English and Spanish were tried with a person's voice, the other twelve so far only with those of a
computer. [BENCHMARKS.md](../BENCHMARKS.md#short-orders-in-other-languages) says how well each of
them did. If one is yours, [tell us](https://github.com/manurueda/dardo/issues) what it gets wrong.

### More that it understands

- **Small things, at once,** without asking Claude: “turn the volume up”, “pause the music”,
  “dim the screen”, “undo”, “copy this”, “close this tab”, “go back”, “reload”, “next section”.
  “Again” goes on with a page, the volume or the brightness.
- **Showing you something.** “Show me where the clock is” points at it and clicks nothing. “Go
  through my tabs, three seconds each” shows you one after another.
- **Trying something out.** **Show what it would do**, in the history, goes through a request again
  and touches nothing.
- **A picture.** “Draw me a giraffe”, with a paint program in front of you. Dardo takes the brush of that
  program, draws one line after another as a hand does, and then its bucket, which gives each shape the
  nearest color of the palette. Where it finds no bucket or no colors, as on many whiteboards, it draws
  the lines alone and tells you. It draws only when you ask for a picture, and only on a canvas. It begins
  with a dot: if that does not show, there is no canvas, and nothing is drawn. Take your mouse, press a
  key or say “stop”, and it stops in the middle of a line. ⌘Z in the program takes the picture back, one
  line after another. It draws on a Mac only, and not while it works behind your windows.
- **Names.** “Learn Supabase” teaches it a word, and **My words** has them all: your products,
  people, places. It hears them better then. If it got one wrong, say so, and that one is gone.
  It knows the names of your apps and of your open tabs and windows by itself. **My words** is under
  **What it knows**, in its window.
- **Shortcuts.** One can stand for anything that you can ask for, also for several things
  at once. They are under **What it knows**, to change and to take away. To write one there, press
  **New** and put its name in quotes: “Good morning”, and below it, what that stands for. “One”, “two”
  and “three” go to that tab of the terminal without your help, and you can turn that off under
  **Voice**.
- **A list of what you have to do.** “Put buying milk on my list” writes it down. “What do I
  have to do?” shows you all of it, and “I have the milk” takes it off. It stays on your Mac
  from one day to the next. The list is large for a moment when it changes. The rest of the time
  its first line is small at the bottom right, and a click opens the list. Turn off **Show my list
  in the corner**, and it is not there.
- **What it should remember.** “Remember that my terminal is Ghostty”, “remember that Marta is my
  partner at the studio, and I write to her on WhatsApp”. It tells you what it kept, also in green at the
  top right, and goes by that from then on: “write to my partner that I am late”. A press on the green
  notice opens it. When you say something that sounds as if it were to hold for longer, it asks once
  whether to keep that. The question goes by itself after eight seconds, and three a day are the most.
- **What it knows.** **What it knows**, in its window, has all of that, with a card for each person,
  folder or thing. Open one to change it or to delete it, press **New** to write one, or search. “What do
  you know about Marta?” opens hers, and “what do you remember about me?” all of it. “Forget what my
  terminal is” takes one thing away, and “forget everything” all of it, after a yes. Only what you say or
  write yourself is kept, and never a password, a code or the number of a card. It allows nothing: paying,
  sending and deleting go by your settings and by what you ask for then. A card that you have not needed
  for three months is no longer sent with what you say, until you name it.
- **Again and again.** “Every 10 minutes, see whether Ada has written” goes on until she has, also after
  a restart. Its ring beside the dart in the menu bar fills until the next time: click it to change or
  stop it. What it finds comes down at the top right, with a button for the app, and stays there until
  you close it. An app that you name is looked at where it is, also behind your windows, and Dardo never
  brings it to the front: when it is closed, or on another desktop, you hear that it is not to be seen.
  What it does for you waits while you type or talk. When a message goes out by it, as in “every 10
  minutes see whether Marta has answered and, if not, ask her how it is going”, it asks you once, when
  it begins: the message, who gets it, in which app, how often and until when. After your yes it goes
  out by itself, to that person, in that app and in those words, and when they are others each time, as
  in “send Ana today's sales every hour”, the question says so. After ten of them it says how many have
  gone out and asks whether to go on. When it is to go out each time that something happens, as in “each
  time Marta writes, tell her that I am driving”, what she wrote while Dardo was closed gets no answer:
  you only hear that she has written, for Dardo cannot tell that from what had its answer before.
  Anybody else, another app, other words, a file, or a link, a phone, a code or a sum of money that was
  not there: then it asks you again. Words that are others each time come from what Dardo reads, so a
  page can have its say in them. It asks you when they want money, a code or a password, or want
  something opened. A lie goes out, and so does any other order in them. When you have begun to write
  something to that person yourself, it leaves that where it is and sends nothing. With nothing written
  there it may press a button that has no name, to open a chat, and in some apps one of those sends a
  thumb up. Where the app does not list what is written there, Claude or GPT looks at a picture of it
  first. When it is not sure, or another model looks, nothing is pressed. Your yes is for that one alone,
  and ends with it. Without it nothing goes out: Dardo only looks and tells you. Two or three sentences
  get a taller card with all of them. One that is too long for that gets no such yes: you are asked
  before each one, as you are before each command in a terminal. So you are when anybody but Claude or
  GPT thinks, or one of their smallest models, unless the
  app itself says whose chat it is, the words stay the same and nothing has to happen first, as in “once
  the tickets are there, tell Marta”. “Now every five” needs no new yes. It asks you each time before it
  deletes, pays, signs in, gives somebody access, or closes, restarts or installs something, and before
  each message if you said “ask me first”.
  When you are away the question goes after half an hour: then you read what waited for your yes. “Stop”
  ends the one that you have just heard of, or all of them when it was none, and says which. What it does
  or says by itself is only what you asked for yourself, never what stands on a page, and whatever it
  looks for, you see it begin. It cannot begin at a time of day, such as every morning at nine.
- **Once it is over.** “Tell me when it is over” waits for what ends by itself on your Mac: a download, a
  command or a run of tests in a terminal, or the answer of Claude Code, also in a tab behind another one.
  Point at the one that you mean, or say its name. When several are at work, and you point at none and have
  none in front, it asks you which one. When nothing is at work, it says so and waits for nothing. When an app
  is too busy to say what is in its windows, it says that, and you can ask again in a moment. The menu
  bar says “Waiting” until then. What comes of it stays at the
  top right until you close it: that it is over, that it ended with an error, or that somebody stopped it. You
  also hear when it has not moved for ten minutes, or its app has not answered for one, and it goes on waiting. Say what comes next, as in “when
  the tests are through, open the report”, and it does that once they went well, and only then. Most of this
  your Mac says by itself, and no model looks. Where it cannot say how something ended, Claude looks at one
  picture of it, at the end. Of an agent in a tab behind another one you hear that it has finished or asks you
  something: its title says no more. What only the screen shows, such as an export in an app, Claude looks at
  every ten minutes. A server never ends, so it says that and asks what to wait for. While it
  waits your Mac does not go to sleep by itself, if it is plugged in. On its battery it does, as always, and
  you hear of it when you are back.
- **A long request** has a bar at the top right of the screen: the step that it is at, and how many
  there are. The list of all of them hangs from it for a moment at the start. Press the bar to see it
  again, and once more to put it away. “Show me the list” and “close the list” do the same with your
  voice, and the work goes on meanwhile. Or rest the pointer on the bar: Dardo stops while you look,
  and goes on when you have taken the pointer away and it lies still.
- **A written procedure**, “do what this page says”, gets a line for each of its steps, up to 40.
  Dardo reads it to its end first. It crosses a step off once the screen shows that it worked, and at
  the end you hear how many are done, and which are not and why. When it is broken off, by you or by a
  limit of Claude, “go on” takes the first open one, for a day.
- **Messages to three people or more** are a list, too, of up to twelve: who gets one, and the message
  word for word, or what a long one is about. You see it before anything goes out, and then they go out
  one after another. When you have named all of them yourself, or chose **At once**, nobody asks you.
  When Dardo had to find out who they are, as in a note, one yes is for all of it, or say first what to
  change: “not to Theo”, “shorter”. You can say that later too, in the middle or after a stop. What is
  still open after half an hour, or after “only to Nora”, Dardo asks about once more, and says who it
  is.
- **Going on with a message.** What you dictate to somebody, or to Claude in your terminal, is written at
  once and goes out three seconds after you have finished. Go on before that, and it goes out later and
  whole. Say “send it”, with the message or behind it, and it goes at once.
- **Changing your mind.** While it works you can add something, or say “not the milk”, and
  that one is not done. What you add has another colour until its turn comes. A part that
  needs your yes waits for you, until you ask for something else. You can hide the list, and it is
  done all the same.
- **When it leaves something.** What sounds as if you said it to somebody else in the room, Dardo
  leaves. Under your words you then read “I did nothing with that.”, so you see when it heard one
  wrong. That is for four words or more.
- **“Report this”** opens an issue on GitHub about what did not work, already written. Say
  what went wrong, and that stands first. You read it there, and send it yourself or not.
- **What is wrong with it.** Not in 0.6.0 yet. “Tell Dardo that the arrow is too small” puts that
  sentence beside your pointer, with one button. It goes to those who make Dardo when you press it, and
  not before.

## Privacy, in detail

### What Claude gets

- With several displays, the pictures are of the one that your pointer is on. When Dardo brings up an app
  or a window that lies on another one, or types in one there, they go there, and stay until you move the
  pointer.
- With **Let me use my Mac while it works** on, Claude gets pictures of the app that Dardo works in, with all
  that its windows show, also where yours lie over them, or when they are on another display than your pointer.
  That begins once Dardo has opened that app or done something in it, and ends with what you asked for: then
  the pictures are of your screen again. What your windows cover of any other app is in none of them. While
  that app shows no window on the desktop where you are, as when one of yours fills the screen, the pictures
  are of your screen, Claude hears that the app is not on it, and it presses nothing in what is yours.
- A picture of the screen can go to Claude as soon as you begin to talk, before your words are
  there, because Claude takes longer to read it than to read them. That is so after an order that
  was about the screen, while the screen keeps still. Mute the microphone, turn Live off, or let it
  listen only while you hold the keys, and none goes that way.
- While something goes on by itself that looks at your screen, such as “every 10 minutes, see whether
  Ada has written”, a picture goes to Claude each time that the screen is another one, also with the
  microphone muted and Live off. When you have named an app, it is a picture of the windows of that
  app alone, behind yours or not, and of the whole screen for as long as that app shows none. Nothing
  goes while the screen is as it was. Its icon stands in the menu bar for as long as it goes on.
- While Dardo waits for something to be over, such as a download or tests in a terminal, nothing goes to
  Claude. One picture of its app does at the end, when your Mac cannot say how it ended. When several are at
  work, their names are on your screen for you to choose from, and Claude does not get them.
- What you told Dardo to remember goes with what you say. While its page is open, it is in the pictures, too.
- Claude Code by itself adds the e-mail address of your account and the date to each
  conversation, and Dardo has no way to leave it out. Dardo itself asks Claude Code whose
  account it is and shows you the address, in the menu. That is for your eyes alone: its place
  is black in the pictures, and the address is in nothing that Dardo sends or writes down.
- While a window of Dardo is open, such as the settings or the history, it is in the pictures
  like that of any app. Its arrow and its questions are not, nor the tip that comes up under your pointer.
- When you ask for a tab and none has that name, your model gets the names of the tabs and windows
  that you have open, at most 40, to find the one you mean. For an app it gets the names of up to
  five that are called nearly so.
- With **Show my Claude usage in the menu bar** on, your Claude Code asks Anthropic how much of
  your plan is used: when you turn it on, and then at most every 15 minutes, or every 2 minutes
  once nine tenths of it are used, while Dardo has nothing to do. No model is asked, and no word and no picture of yours goes with it.
- If you picked another model, that one gets all this in place of Claude. The app names everybody
  who gets something, under **What is sent** in the settings.

### What stays on your Mac

- To open no page twice, Dardo reads which one each window of your browsers shows, before it opens
  a link. No model gets those addresses, and no log has them.
- Your Mac judges which steps are risky, unless you name a model for that (`decider`).
- Settings and memory are files that only you can read, in `~/Library/Application Support/Dardo`.
  `knows.md` has all that Dardo knows, and you can write in it, too. An older version of Dardo reads
  `memory.json`, which has all of your sentences, and of the rest as much as that version can keep. The
  last 12 things that you asked for are in it, too. The rest of the history is in no file, unless you turn
  on the record below.
- `diary.txt` in that folder says what happened when something did not work. Of your words it
  has only how many letters they had.
- What goes on by itself is in `~/.dardo/repeats.json`, which only you can read, so that it still does after
  a restart. Of something that you wait for to be over, its name and its place on your Mac are there until
  then.
- `~/.dardo/last-payment.json` has the time of the last payment, and nothing else of it. So for an hour the
  next one waits for your yes also when you have started Dardo anew or chosen another AI for it.
- **Delete all**, at the bottom of the history, deletes the history, all that it remembers, your
  notes about apps, the diary, the record with its pictures, what is recorded of your voice, the list
  of what was sent to those who make Dardo, and the list of tasks that an older version kept. It leaves the time of the last
  payment, or the next one would not wait.

### Two switches that are off until you turn them on

They are under **Privacy** in the settings. What they keep never leaves your Mac.

- **Keep what I ask, what came of it and small pictures, for 14 days.** `record.jsonl` in `~/.dardo`
  then has a line for each order: your words, the app in front, what was done, what you were asked
  about it and said to that, what came of it and how long that took. `dardo tried` finds in it what
  did not work. The folder `pictures` beside it
  has small pictures of the screen, for the history: one for each app, page or tab that Dardo went
  to, and at most six for an order. When Dardo typed something, or you spoke of a password, a key or a
  code, the line has only the number of letters, and there is no picture. The number of a card and
  what goes with it are never in the line: "•••" stands there. A password that you say
  without calling it one is in it, unless it was typed into a password field. Turn the switch off, and
  the record is deleted, with its pictures.
- **Record my voice, for 7 days.** This is there to find out what the speech model misheard. Each
  phrase is kept in the folder `voice`, beside the diary, with the second before it, the words that
  were understood and the name of the microphone. Whoever talks near you is in it, too. While it
  records you, the menu says so. Each phrase goes after 7 days, and its sound before that when all
  of them take more than 1 GB. **Delete what is recorded**, under the switch, takes them at once.

### What those who make Dardo get

From 0.6.0, nothing: it has no switch and no button for what follows, and asks for none of it yet.

Later, nothing unless you want it. Two things can go to them, and each only by you:

- **Anonymous usage data**, once you have said yes. Dardo asks you once, on a small card at its arrow in
  the menu bar, some time after something that you asked for went well. The check on it is empty. If you
  do nothing with it, that is a no, and Dardo does not ask again. **Send anonymous usage data**, under
  **Privacy** in the settings, turns it on and off whenever you like. Then they get on which days Dardo was
  open, and of each thing that you asked for:
  - whether it was done, failed, was stopped or ended in a question, in how many steps, how long it took
    and how long until the first of them
  - which check of Dardo stopped it, by the name that this has in the code
  - the language you spoke, and whether your plan, a key, your own server or another service thinks
  - the versions of Dardo and of your system
  - a random number, made from nothing of your Mac or of you: there is a new one on the first day of each
    month and each time that you turn this on, and turning it off throws it away. It shows how many people
    use Dardo and whether they come back, and nobody can be followed for longer than a month
- **A sentence of yours**, each time that you want to tell them something: “tell Dardo that the arrow is
  too small”. It stands beside your pointer as it was understood, and goes out when you press **Send to
  Dardo**: letter for letter, with nothing else but a random number of its own. Say it again and it is
  another one. Say anything else, press Esc or leave it alone, and it is gone.

No word that you said to Dardo otherwise, no text, sound or picture, and no name of an app, a page, a file
or a person is in the first of the two. [All that can be in them](../brain/usage/all-that-is-sent.txt) is
one short list, and a test holds the code to it. **The data that was sent**, under the switch, shows you the
last 20 as they went, or an example when there is none yet. Whoever has set `DO_NOT_TRACK` is never asked.

Where they go is said when a Dardo is built, and stands nowhere in the code. One that was built without it,
as yours is when you build it yourself, asks you for none of this and has neither the card, the switch nor
the button.

### What cannot be known

The fields for a password are black in the pictures and read by nobody, also while a page shows what is in
them. So are those for the number, the date and the code of a card, and those for a code that was sent to
you. That is so in the app in front, and in the windows that you see behind it. In the app in front, a page
that has just opened with something in such a field can be read for up to half a second.

**Behind the one in front it takes a moment**, because no picture waits for those windows. One that has
just come up there can be read for about a second, and a page that scrolls or changes there by itself for
some seconds. An app that is built with Electron, such as Slack or VS Code, says nothing of its fields
before it was in front once. Share one app only when that matters.

Apps that keep passwords, such as Passwords, 1Password and Bitwarden, are black wherever they stand, from
the first picture on. So is the page where a browser keeps passwords and cards, behind the app in front
after the same moment. Dardo opens them for you, and does not look into them.

It knows a field by what its app or its page calls it. One that is called nothing of the kind looks like
any other, and so does a number that stands in the text of a page.

### “Report this”

“Report this” opens a page of GitHub that everybody can read once you send it. Say what went wrong
with it: “report this, you clicked the wrong button”. The page begins with that, and with what you had
asked for, in a sentence or two that the model writes in English. Then come the steps of the whole job,
with the app, the kind of thing and what came of each. Where Dardo asked you something, the rule is there
that made it ask, with what you said and after how long. The last lines say with what: the versions of
Dardo and macOS, your screen, your language, who thinks and how Dardo works for you.

Your words are not in it as you said them, and no text that was typed. Names in quotes, names with a
capital, numbers, addresses, the titles of tabs and windows, the words you added in the settings, what
you told Dardo to remember and what is on your list are left out. The names of apps stay. A name in
small letters can still stand in what the model wrote, and so can one in a language without capitals:
read it before you send it.

## What waits for your yes

### Money

Dardo asks before it pays, with what it costs and who gets it when the page says so. It waits for a
yes that says so, too: “yes, pay”, “pay it”, “buy it”, “go ahead and pay”. A “yes” alone pays nothing,
because it can be meant for somebody else in the room. Then Dardo tells you once what to say, and goes
on waiting. Take your time to find your card: this question does not end by itself. When the button has
gone by then, Dardo pays nothing and says so. When it costs something else, it asks again. It says
“Paid” only once the page shows that the shop has the order.

Speaking of money is no payment. What you bought, what something costs, and words for a chat, a mail, a
note or an agent in your terminal go their usual way. That agent has to ask you itself before it pays.
A button that agrees to something, orders it or signs it waits for “yes, pay” all the same, and so does
any other beside a price. Once you ask Dardo to buy or to pay something, whatever may be the payment
waits for it, with a price in sight or without one, and so does what it writes to whoever sells it in a
chat or on a page, unless the words are yours: your whole sentences, with the marks that you did not
say. In a terminal a list, or a line that is no sentence, can be a command and waits too, but not where
Dardo sees the box of Claude Code. A text that may make somebody pay is asked about like any other,
without the card.

### Three switches

Under **Before it acts** they say what it does without asking you:

- **Send messages** is on. Turn it off, and it asks each time before it sends something, also when you
  told it to. A button without a name may send, too: it asks about the first one when something is there
  that could go out, such as a text that is not sent yet, and again once it has written another message.
  What goes out again and again asks once, when it begins, with this on or off. What you ask an AI in
  your browser goes out [without a question](#what-you-ask-an-ai) when nobody else reads that chat.
- **Pay** is off. Turn it on, and what you asked it to pay or buy needs no yes. You always have three
  seconds to say “cancel”, or more if you chose more. Money you never spoke of still waits for “yes, pay”.
  So does, for an hour, whatever may be the same payment once more: the same sum, the same button, or the
  same order said again. The question says that it seems to be paid, or that Dardo can't tell. The next
  bill goes by itself.
- **Type passwords** is off. Dardo then types one by itself only when you asked it to sign in. Turn it on,
  and it also types one that you gave it in the same request. With **At once** as well it asks about none, not
  even about one that you did not give it. It never looks one up.

### What you ask an AI

With **Send messages** off, “ask ChatGPT what the weather is” is sent without a question when all of this is
so, and in every other case Dardo asks first:

- You said it, in English or in Spanish, for that AI or for the chat in front of you. Out of it Dardo may make
  “What is the weather?”, and nothing that you did not say.
- The address is one that only you read: a new chat with ChatGPT or Grok, or any chat with Claude or Gemini. A
  project, a group, a GPT or a Gem that somebody made and the page behind a shared link ask, and so does a chat
  with ChatGPT or Grok that goes on, because its address does not say who else reads it. A chat of yours with
  Claude or Gemini that you have shared by a link looks like any other, so there it does not ask: who has the link
  reads what stood there when you shared it, and with Claude also what came later once you update the link.
- In the box is what Dardo wrote and nothing else: no text that was there before, no file, nobody called into
  the chat, and no button that Dardo does not know. It knows them by their names in English, and those of
  ChatGPT and Gemini in Spanish too. It knows too little yet of the page of Copilot, and of that of Grok once
  you have signed in, so there it asks. It also asks in ChatGPT's Work, which can act in your other apps.
- On the way there Dardo opened pages and wrote. If it pressed anything else, it asks.
- It speaks of no money and no password, and it does not say yes to something that the AI has asked you.

It can tell all that on a Mac, in a browser. In the apps of these AIs, and on Windows and Linux, it asks.

### Whatever you choose

- These always wait for your yes: money, as said above; a password that you did not ask it to type, unless
  you turned **Type passwords** on and chose **At once**; what another program asks for; a command that
  hides what it runs, in codes such as base64, in pieces, or
  because it comes from another computer, and the question shows you what comes out or where it is from;
  a line for the terminal that is too long to check; a second Dardo; and a change in Dardo itself that you
  did not name. Apart from money, no answer after a minute is a no.
  While the screen is locked, nothing goes by itself.
- Dardo never types a command such as `rm -rf` or `sudo` into a terminal, whatever you say. On the Mac it
  types one into a script after your yes, and the question shows you the command. It does that only where it
  knows that nothing runs what is typed: in a file that is open in VS Code, Cursor or Xcode, and in TextEdit,
  Notes, Pages, Word, Bear and Google Docs. From there to your next request it still writes, saves, selects,
  copies and scrolls without asking. Before everything else that it presses, opens or types in a terminal it
  asks, and tells you what the script would run: any of that could start it. What is to be done again and
  again it does not begin in that request. A later “run my script” is an order of its own, and like most of
  what you ask for it runs without a question.
- Two more wait, unless you chose **At once**: messages to three people or more whom you have not all
  named yourself (one yes is for all of them, and whoever is not on that list gets nothing by it), and
  what you said not to do. With **At once** Claude Code looks a second time at what you said not to do,
  and then does it or leaves it. It does not ask you, unless that sends or deletes something after you said
  not to: if Claude still wants it then, it waits for your yes. What you dictate to a program in a terminal
  goes there without that: a “don’t publish it” in it is for whoever reads it.
- Only Claude Code gets that second look. When another model thinks, what you said not to do waits for
  your yes with **At once** too. One yes to a message is enough for the others of that request, and is
  none to what deletes.
- Dardo reads what you said not to do in English and in Spanish. Of the other languages it only knows the
  “not”. What it would send or delete then counts down as ever, and with **At once** and another model
  than Claude Code it waits for your yes.
- After “don’t delete anything” a command in a terminal that deletes waits too, such as `rm`, `trash` or
  `git clean`. After “don’t send it yet” so does Return behind a text, where Dardo cannot tell which
  field that is in.
- After “run the tests, but don’t push” the command that you named waits for your yes, whichever way you
  chose: there `git push`, and `make deploy` after “don’t deploy it”. All else goes as before, `git commit`
  too. That is over with your yes, which is for this command alone, or once you want it after all: “ok, push
  it”. What pushes, commits, publishes, deploys, merges, applies, installs or takes something down Dardo
  knows in fourteen languages, and any other command by its own word, in English and in Spanish. A button that
  says the same waits as well, such as “Push origin”. What an alias or a script with another name does, it does
  not know.
- “Yes to all” and “don’t ask me again” end the questions about what it is doing now, whichever way you
  chose. Money, and what is always asked about, wait all the same. With your next request it is as
  before.
- During the countdown anything you say stops it, except “yes” and “thanks”. After “wait, save it
  first” it saves first. The time stands still while you talk.
- With **Ask me** all that it announces waits for your yes, and **Pay** and **Type passwords** do not
  count.
- A file opens by its path, unless it would run something: a script, an installer or a disk image you
  open yourself.

## Other programs

Claude Code, or any other agent that knows MCP, can ask Dardo to do something. Turn on **Let other
programs use Dardo** in the settings, and press **Add** beside Claude Code there.

In a terminal that button is:

```sh
claude mcp add --scope user dardo -- /Applications/Dardo.app/Contents/MacOS/Dardo mcp
```

Then tell Claude Code “ask Dardo to open the budget and tell me the total”. It waits until that is
over, and hears what was done and said and why something was not. Any other agent that knows MCP
starts the same program with `mcp`. You read who asks beside the arrow and in the history, and you
stop it as always. Whatever your settings say, what another program wants to send, pay, delete, close,
restart or install waits for your yes. It is told nothing of what Dardo knows about you, and cannot open
that page. When you have it open yourself, it is on your screen, and that is what another program can ask
Dardo to look at.

### The command line

The app is also a command:

```sh
alias dardo=/Applications/Dardo.app/Contents/MacOS/Dardo   # where you put it
dardo doctor     # what works here, and what to fix
dardo models     # who can think for Dardo, and what each one needs
dardo use        # asks who should think, such as a server of your own, and tries them at once
dardo key openai # asks for your key and saves it in the Keychain, without showing it
dardo use openai # from now on that one thinks, also in the app when it starts again
dardo use claude-code:claude-opus-5-6 --effort high   # another of its models, and how much that thinks
dardo tried      # what you asked for and looks as if it had not worked
dardo help
```

In the app you choose who thinks by its key, at the top of **General**, and need no new start.

Whoever you take does all that Claude does, and gets what Claude would get: your words, once they are
text, and pictures of your screen. Your voice stays on your Mac. With a key you pay for each thing that
Dardo hears and does not know by itself, and nobody has measured yet how well each model does.

A small model on your own computer, such as `qwen3-vl:4b-instruct` with Ollama, is for orders that you type,
one step at a time. How large one has to be for orders that you speak nobody has measured: that one, with four
billion parameters and no graphics card, came to the end of none of the five that we gave it, in two to five and
a half minutes each. It also said that it had sent what it had only typed. Dardo stops such words where it knows
better, but once a Return was pressed it believes them. Look yourself all the same.

Some keys are paid by a plan by the month, among them those of Mistral, Poe and Ollama: `dardo models` has
them under a title of their own. A server of yours at another address is named with `--at`, as in
`dardo use ollama --at https://your-server/v1`. An Ollama behind a proxy that lets only `/v1` through is
taken as `openai-compatible`, and so is whoever is not in the list but speaks Chat Completions:
`dardo use openai-compatible:MODEL --at ADDRESS`.

Some servers leave what a model only thinks in its answer, and nothing of that may run. So the first
answer of a model runs once it is whole, each time that Dardo starts, and from the second on each line
runs as it is written. `dardo use` refuses a server of yours that gives only the end of such a thought,
and says what to start it with.

`dardo serve` opens the brain for a front end of your own, which talks to it as
[protocol](../protocol/README.md) says. It takes API keys from its environment, or as `dardo key` saved
them: a saved one goes only to the address that your settings had for it then.

What the app does not show can be set in `~/.config/dardo/config.toml`: every setting is in
[config](../brain/kernel/src/config/mod.rs). There `live_provider` names somebody else to talk with, or
nobody: `off`. `dardo use` writes `provider` and `live_provider`, while a `provider` that you write there by
hand only does things and talks with nobody, unless it is Claude Code. `openai:default` in `live_provider` is
the model of OpenAI that Dardo recommends, because `openai` alone is its voice service there.
`models.claude-code` and `efforts.claude-code` are the model and the effort that you chose of that one, and
each of the others has its own.
A voice service of Google, OpenAI or Qwen can be your `live_provider` for `dardo serve`, and then your voice goes
there.
`stt = "parakeet:ultra"` has another model write down what you say, in 25 languages of Europe.

## Windows and Linux

There is a first preview for both: Dardo in a terminal, where you say or type what you want and it does it
with your mouse and keyboard. It has the same brain and the same speech model, and it answers in writing. Tests
try each change in real windows of both systems, but **nobody has told us yet how it does on a desktop of
their own, or with a microphone of their own**. [How to try it](preview.md) takes a page.

The guides for [Windows](../windows/README.md) and [Linux](../linux/README.md) say what works there and
what does not. A shortcut that you tell it holds until the program ends. One that is to stay goes into
`config.toml`, as `mail = "open Gmail"` under `[shortcuts]`.

## Development

```sh
./check.sh        # format, lints and more than 7,600 tests, without network or screen
```

[ARCHITECTURE.md](../ARCHITECTURE.md) says what is where, and [CONTRIBUTING.md](../CONTRIBUTING.md)
how to change it.

### From source

You need [Rust](https://rustup.rs) 1.92 or later and Apple's command line tools
(`xcode-select --install`).

```sh
git clone https://github.com/manurueda/dardo
cd dardo
SIGN=local mac/program/package/build.sh
open target/package/Dardo.app
```

`SIGN=local` signs the app with a certificate made for your Mac, in a keychain of its
own. With it macOS keeps the permissions you gave when you build again. A release has
another signature, so your own build tells you when there is one and does not take it.
