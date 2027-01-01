# Security

Dardo sees your screen and can use your apps. Treat it like somebody who sits
at your computer.

## Tell us about a hole

Report it privately: on GitHub, **Security > Report a vulnerability**. Please do
not open an issue for it.

What counts, above all:

- a line that acts although the mode, the gate or the user said no
- a picture, a text or a sound that leaves although nobody agreed to it, or that
  shows a password field, what is of a card, an app for passwords or an app that was
  not shared
- a key or a token in a log, an error or a file that others can read
- a page, a file or another program that makes the brain do something

## What it relies on

- **Your account.** A program that runs as you can read what Dardo reads.
  `dardo mcp` comes in through a socket that only you can open. `dardo
  serve` takes whoever connects from this computer, and no page of a browser:
  start it only while you use it.
- **Who asks.** Another program can ask for nothing until you turn on "Let other
  programs use Dardo" in the settings. Then you read who wants what, by the name
  that the program gives itself. What it wants to send, pay, delete or close waits
  for your yes, and no setting turns that off. It hears what Dardo did and told
  you, and gets a picture of the screen after that, or when it asks for one. Claude
  Code sends that to Claude like all it works with, and keeps it with its
  conversations.
- **What apps say of themselves.** A password field is known because its app calls
  it one, or because its name says so in one of the languages that Dardo hears. So are
  the fields for the number, the date and the code of a card, and for a code that was
  sent. All of them are black in a picture, and a model reads the names of the last
  two and whether something is in them. In the windows behind the one in front they
  are black, too, but no picture waits for that: a window that has just come up there
  can be read for about a second. After that they are looked through when something
  changes there, one app each second, so that a page that scrolls or changes by itself
  can be read for some seconds. In the app in front, a page that has just opened with
  something in such a field can be read for up to a second. An app that is built
  with Electron says nothing of its fields before it was in front once. On Windows and
  Linux only the field that has the keyboard is sure to be black in a picture of the
  whole screen.
  A field that an app draws by itself, without telling the system, looks like any
  other, and so does a number in the text of a page. Share one app instead of the
  screen when that matters. While no app says which field has the keyboard, Return
  runs without a question, and it may send what is there.
- **What lies behind your windows.** With "Let me use my Mac while it works" on, a
  model gets pictures of the app that Dardo works in, with all that its windows show,
  also where yours lie over them: from the first line that goes there until what you
  asked for is through. What has to be black is black in them, too. What your windows
  cover of any other app is in none of them.
- **What you wait for.** To tell you when a download, a command or an agent is
  through, Dardo asks macOS once for the files that your browsers write, the commands
  in your terminals and the titles of your tabs, and then once a second for that one
  alone. It reads nothing of what is in a file or in a terminal. The names stay on
  your Mac: you see them when it has to ask which one you mean. A model hears only
  that it is a download in Chrome, say, and when nobody can say how it ended, it gets
  one picture of its app.
- **Which apps keep passwords.** On a Mac, Dardo knows them by a list (`closed.rs` in
  `brain/lines`): it opens them and does not look into them, and no line copies, cuts
  or drags out of them. One that is not in the list looks like any other app, and on
  Windows and Linux all of them do.
- **The gate.** What is risky is found by rules on the words and by a judge, and
  neither is perfect. A page can hold words that are meant to fool the model.
- **Your words.** What you asked for runs without a question, unless it costs money
  or you turned that off for what it sends. That is read from
  what you said or wrote and never from the screen, but it is about the kind of
  thing: after "send it to Ana", a step that sends something else runs too. With
  Live on, whoever the microphone hears can ask for something, but not while you
  are on a call on this Mac.
- **Who reads what you ask an AI.** With **Send messages** off, your own words go to an AI in your
  browser without a question [when nobody else reads that chat](docs/REFERENCE.md#what-you-ask-an-ai).
  Dardo tells that from the address, and from what stands around the field, never from what the page
  says of itself. A chat of yours in a shared project of Claude has the address of any other and goes
  out as they do: its makers say that nobody else in the project reads it. So does one with Claude or
  Gemini that you shared by a link: their makers say that whoever has the link does not read later
  words, with Claude until you update it. Dardo does not know who else uses your account, nor what your
  company can read of a plan that it pays for, and an extension of your browser can change any page.
  Once one of these pages looks different, it asks again until somebody has looked at it.
- **Buttons without a name.** Many have none, and nobody can say what a press on one
  does. With **Send messages** off, Dardo looks first whether something is there that
  could go out: a text that it wrote, a message that you have begun or, once you asked
  it to send something, any text and any open message. Then it asks: once for what you
  want, and again for each message that it writes. When nothing is there it presses
  without a question, and so it does where the app tells nothing of its window and you
  did not speak of sending. An app that lists its buttons and not its box for a message
  looks as if nothing were there. With **Send messages** on it asks about none of them,
  unless you said not to send what it wrote.
- **A page that has just opened.** A browser shows a page before it tells other programs
  what is on it. Dardo waits for that before it presses there, up to five seconds, and
  then asks you, whatever you have turned on. So it does with an app that gives no
  answer, and with a Chrome too busy to look at its page again. Before a Return on
  Windows and Linux it waits up to fifteen seconds until the browser says which button
  has the keyboard, and then presses it without a question. On a Mac a Return does not
  wait for that yet: on a heavy page that has just opened it presses the button that has
  the keyboard, also one that pays. What a page hides from screen readers Dardo cannot
  see: it presses there without a question.
- **A button that had the keyboard before.** Firefox on Windows does not say which button
  has the keyboard when it had it before Dardo first looked at that Firefox. It says "the
  page", until the keyboard goes to another place on it. Until then a Space presses that
  button without a question, also where it pays, and a Return does after five seconds in
  which you can say no.
- **The last moment before a press.** Between the look at a button and the press lies a
  tenth of a second, in Chrome up to three and on a slow machine a whole one. What comes
  over the button in that time is pressed without a question, also when it pays, and so is
  a button that says "Pay 40 €" only once the pointer is on it. After a press that can have
  brought something Dardo waits three tenths of a second before it looks at the next
  button: for a moment a browser goes on naming the one that was there.
- **The same button in every row.** Before Dardo deletes, sends or pays, it compares what
  stands beside the button with what the AI saw there. When a list has moved since, it
  presses nothing, and the AI looks again. It compares pictures: it cannot tell rows that
  look the same, nor see a list that moves in the last moment before the press, less than
  half a second. When the button is in a toolbar, it does not see that you chose another
  row meanwhile. With a voice service, which sees the screen all the time, it compares
  nothing.
- **Words that it missed.** Dardo can hear that you said something and not know what, or
  hear a "no" and not know to what. What you had asked for goes on then, and it asks
  before the next thing that sends, deletes, pays, closes or saves, and before it
  presses something without a name. To scroll, to search, to open a page, to follow a
  link or to write where it can put back what stood there it does not ask.
- **Its own settings.** Dardo sees its own windows like those of any app and can
  use them, and a page can hold words that tell it to choose "At once" in place of
  "Ask me" or to delete what was recorded. So nothing in them changes unless you named
  it yourself, as in "turn off Live in Dardo", or said yes. No switch turns that
  question off, and the app refuses a line that was not checked for its windows. To open
  them, to go from page to page, to look around, to scroll, to open a task of the
  history or a menu and to write in a field needs no question. A setting is known by the
  name that stands beside it: in other words than those, or in another language, you are
  asked once. A line that names one of its files by its path, to open it or in what it
  types, waits for your yes in the same way.
- **Whoever talks.** With Live on, everything that the microphone hears goes to
  Claude as words, and a picture of the screen can go along with them or ahead of
  them, when somebody begins to talk. Half a second after another app begins to use
  a microphone, as on a call, it hears nothing more until that is over, unless you
  tell it to with Control twice. What macOS hears by itself, as for "Hey Siri", does
  not count. It knows nothing of a call on a phone beside your Mac: mute it for that.
  Where others talk beside you, choose "Hold ⌃ to talk" under "Voice" in the settings:
  the microphone is closed until you do. Whoever talks at that moment is heard with you.
  On Windows and Linux the microphone is open for as long as Dardo's terminal is, once you
  have said yes to it. There Control twice only mutes it, because other programs have those
  keys, too: to be heard again you type `unmute`, or keep Control down the second time, for
  that long. On Wayland Control does nothing: Super+Enter mutes it, and lets it hear you
  again. With the keys down it hears you for two minutes at most, because a desktop may
  not say that they went up. It can take three seconds until it knows of a call, the
  words go to whoever thinks, and `--stt off` never opens the microphone.
- **Your silence.** What you did not ask for is on the screen for three seconds, or as
  many as you chose in the settings, and then it happens, unless you say anything but a
  yes or thanks. With "At once" in its place it just happens, and so it does once you
  say "yes to all": also messages to many people, and what you had said not to do, if
  Claude Code still wants it after a second look. Only what sends or deletes, after you
  had said not to, waits for your yes then, and not what you dictate to a program in a
  terminal. With any other model, all that you had said not to do waits for it there too.
  That is read in English and in Spanish;
  in another language whatever sends or deletes waits then, once there is a "not" in
  your request. After "don't delete anything" a command in a terminal that deletes
  counts too, after "don't send it yet" a Return behind a text, where nobody can tell
  which field that is in, and after "don't push" the command that says so itself: `git
  push`, but no alias and no button that does the same. Who does not look does not see
  it, and while the screen is locked nobody can: then it waits for a yes. A password that
  you did not ask it to type waits for one, unless you turned **Type passwords** on and
  chose **At once**. What another program asks for always waits, and so do a line that
  starts another agent and a command that hides what it runs: one in codes, as in
  `echo … | base64 -d | sh`, one whose name is put together from pieces, and one that
  gets its text from another computer or from a file in codes. These wait after "yes to
  all" too. The question has what comes out in place of the codes, or says where it comes
  from and that nobody can see what it does.
  For everything else there is "Ask me" under "Before it acts" in the settings: choose
  it when you leave the agent alone, or with pages you do not trust.
- **Commands that destroy.** Those it knows, such as `rm -rf` and `sudo`, it never types
  into a terminal, nor when they are in codes that it can read, and there are others that
  it does not know. It reads the line, and not the files that the line starts: a script,
  an installer or a package runs whatever stands in there. On the Mac it types one
  into a file that is open in an editor after your yes, and shows you the command before.
  Until your next request it then writes on, saves and moves about in that file without
  asking, and asks before everything else that it presses, opens or types in a terminal:
  what it has written does not run without another yes, and the question says what that
  would run. A later "run my script" is an order of its own, and like most of what you
  ask for it runs without a question.
- **Your money.** It goes out by a yes that says so, "yes, pay" or "buy it", and never
  by "yes" or by silence. Whoever says the whole of it near the microphone is believed,
  and so is a click on **Yes**. The question waits until you answer. After your yes
  Dardo looks at the button once more, and presses nothing when it is another one or
  costs something else by then. Of an app that says nothing of its buttons it can only
  compare the picture. With **Pay** turned on in the settings, what you asked it to pay
  happens after three seconds, or as many as you chose, unless you say anything but a
  yes. For an hour whatever can be the same payment once more waits for your yes all the
  same. Dardo tells by the sum, the button, who gets it and your words, and by what the
  model read on the page. When it closes, and when you choose another AI for it, it
  forgets them and keeps only when the last one was: for the rest of that hour each
  payment waits for your yes. With "Ask me" that switch does not count.
  With "Ask me", once you say "yes to all" a Return does not wait for a yes yet: it presses
  the button that has the keyboard, also one that pays, unless you spoke of money or turned
  **Send messages** off.
  Dardo knows that something costs money by the words of the button
  and of the question around it, and by what you asked for: a button that hides that it
  pays, in a request that never spoke of money, looks like any other. When you told it of
  money and did not ask it to pay, as in "where can I buy tickets?", it looks at the
  window, too. A button that says neither that it agrees to something nor that it orders,
  sends or signs it goes without that yes there, unless a price, a basket or a card is in
  sight or Dardo cannot read the window. A price that you would have to scroll to is not
  in sight. What it costs is read from the button and its question, and not from the rest
  of the page: look at the total yourself. What it writes for you in a chat, a mail or a
  note, or to a program in a terminal, pays nothing by itself, and sending it does not
  either: an agent that reads it there and can pay has to ask you. A command in a terminal
  can pay, so it waits for that yes once you spoke of money. A list, or a line that is no
  sentence, counts as one, unless Dardo sees the box of Claude Code there, which reads it
  as a text. What you dictated is yours while each whole sentence of yours is in it: one
  that lost its "if" waits. So does a plain yes that Dardo would give to a program that
  wants to pay. Once you asked it to buy something, all that it answers in a chat or on a
  page waits for that yes, unless they are your own words. What it answers a program in a
  terminal, or one that you told it to talk to, does not: that program could take it for a
  yes.
- **One yes for what repeats.** "Every 10 minutes ask Marta how it is going" asks you
  once, and then sends while nobody looks. It asks that only where all of the question
  stands on its card. With a message that is too long for it, and with each command in a
  terminal, you are asked every time. By that yes one message goes out at each turn, and
  ten in all: then it asks you whether to go on, and until you say yes nothing more goes
  out. They go out with the words that were on the card, to the person and in the app
  that were on it. Right before, a model looks at a picture of the chat and says whether
  it is that person, and rules check the rest. When it is not, or not surely, you are
  asked. The same holds for what a message waits for: Dardo has to see that surely. Only
  Claude and GPT are believed in both, and not their smallest. With any other model you
  are asked before each one, unless the app itself says whose chat it is, the words stay
  the same and the message waits for nothing. And when one goes out each time that
  something happens, what happened while Dardo was closed sends nothing: you only hear
  of it, for Dardo cannot tell that from what had its message before. Once something is
  typed there, Dardo presses no button that has no name, for it may send. With nothing
  typed it does, to open a chat, and in some apps one of those sends a thumb up. Where
  the app does not list what is written there, Claude or GPT looks at a picture of it
  first. When it is not sure, or another model looks, nothing is pressed. One that sends
  and is called something else, such as "OK", it does not know. Two chats of the same
  name can still be taken for each other. Where you have begun to write there yourself,
  nothing goes out, and you hear so. Where you let the words change each time, the model
  writes them from what it reads, so a page can have its say in them. Rules ask you when
  a link, an account, a phone, a code or a sum of money is in them that you had not
  spoken of, or when they ask for money. They are rules of words, for Spanish and
  English. So the model that looks is asked as well, in any language, whether the
  message wants money, a code or a password, or wants something called, opened or
  installed. Then you are asked. It can be wrong. A lie passes, and so does an order
  without any of that. "Stop" ends it, and your yes with it.
- **The names of your tabs.** When you begin to talk, Dardo reads the names of
  the tabs and windows that are open, so that it hears "go to Invoices" right and
  can go there. They stay in the memory of your Mac until the next time. Only when
  none has the name you said does your model get them, to find the one you mean: at
  most 40, and also of those that no picture shows, as in a private window behind
  another. No log of Dardo keeps that list, and with one app shared it is that
  app's alone.
- **The addresses of your pages.** Before it opens a link, Dardo asks your
  browsers which page each of their windows shows, to go there when it is that one.
  It may press a tab to see what is in it, and goes back when it is another page.
  Which tab came up for a link that it opened is in its memory until it ends. Your
  model hears that a page was open already, and never an address. No log has one,
  and no file of a browser is read. Links leave the private windows of Chrome
  alone. Those of other browsers cannot be told from the rest.
- **What you ask, if you want a record.** "Keep what I ask, what came of it and small
  pictures, for 14 days" in the settings is off until you turn it on. Then
  `~/.dardo/record.jsonl` has your words, as they were understood: that is the
  point of it. It also has what other programs asked for, with their names. It never
  has what Dardo typed, what is in your files, or keys. The words of an order are only
  counted when you speak of a password, a key or a code in it, or when something of it
  was typed into a password field. Of the number of a card, of what goes with it and
  of a code, the words stay without the digits. A password that you say for anything
  else, without calling it one, is in it. When a model gives up or asks you something,
  that is there in its own words, which can be about what was on your screen. What
  you were asked about a step has "…" in the place of each name.
  For each app, page or tab that Dardo went to, `~/.dardo/pictures` has a small
  picture of the screen, with all that was there: also a mail or a chat. They are the
  pictures that a model can get, only smaller: what a model may not see is black, and
  there is none while Dardo holds the screen back, nor of an order whose words are only
  counted or lack a number.
  No report has one. Only you can read these files, and so can a program that runs as
  you.
- **What Codex keeps.** With a ChatGPT plan, Dardo takes Codex 0.162 or newer. An older one keeps what you
  said and the picture of the screen in a log of its own, `~/.codex/logs_2.sqlite`, for ten days.
- **Your recordings.** "Record my voice, for 7 days" in the settings is off until
  you turn it on. Then the sound of what you say lies on your disk, with the words
  that were understood: also a password that you say aloud, and what others say near
  you, so tell them. It is in `~/Library/Application Support/Dardo/voice`. Other
  people with an account on this Mac cannot open it, but every program that runs as
  you can. Dardo sends nothing of it anywhere, and while it records you, its menu
  says so. Each phrase goes after 7 days, and "Delete" takes all of them at once. A
  backup of your Mac, such as Time Machine, can hold them for longer.
- **What we learn of you.** From 0.6.0, nothing: it asks for none of what follows yet.
  Later, nothing until you say so. After your yes to "Send anonymous
  usage data" we get on which days Dardo was open, and of each thing that you asked for
  how it ended, how long it took and in how many steps, which check of ours stopped it,
  in what language you spoke, and whether your plan, a key, your own server or another
  service thinks. With it go the versions of Dardo and of your system, and a random
  number, made from nothing of your Mac or of you: there is a new one on the first day of
  each month and each time that you turn this on, and turning it off throws it away. It
  shows how many people use Dardo and whether they come back, and nobody can be followed
  for longer than a month. No word of yours, no name, no app, no page and no file can be
  in any of it: it is made only of numbers and of words that stand in our code, and has
  no place for a text. When you tell Dardo what
  is wrong with it, that sentence stands beside your pointer, and it goes out only when
  you press **Send to Dardo**: letter for letter as you read it there, so also with a
  name that you said in it, and with nothing beside it. All that can go out stands in
  `brain/usage/all-that-is-sent.txt`, and a test fails when the code can send anything
  else. The last 20 are under "Privacy" in the settings, as they went. The code names
  no address to send this to: whoever builds a Dardo has to give it one. Without one it
  asks for nothing of this, and has nothing to press.
- **Your keys.** What `dardo key` asks you for goes into the Keychain of macOS, the
  Credential Manager of Windows or the keyring of a Linux desktop, and into no file of
  Dardo. A key that you paste into the app, at its first start or later in its settings,
  goes there as well, once that service has answered with it. It is read when that service
  is to think for you, and goes only to the address that your settings had for it when you
  saved it. If they name another one later, also by somebody else's hand, it stays where
  it is. Then Dardo names that address, and asks you again before your screen goes there
  and before you type a key for it. A program that runs as you can ask for your keys there,
  too: macOS asks you first, the other two do not.
  A key in a variable of your environment goes to whatever address the settings name, and
  can be read by every program that you start after that. Claude Code and Codex get none
  of them.
- **The key of the author.** The app updates itself from the releases of this
  repository, and nothing of a newer version runs before macOS found it whole and
  signed by whoever signed the app that is there. That key is not on GitHub:
  whoever gets into the account can publish a release, and no app takes it.

[README.md](README.md#privacy) says what leaves the computer and what it asks first, and
[docs/REFERENCE.md](docs/REFERENCE.md#privacy-in-detail) has all of it.
