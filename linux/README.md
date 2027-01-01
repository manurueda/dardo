# Dardo for Linux

A first preview: one program, for a terminal, on X11 and on Wayland. You say what you
want done, or type it. The brain is part of it, so nothing else has to run, and it opens
no port.

`Dardo-for-Linux.tar.gz` holds the program, how to start it and which packages
it needs. It is for Intel and AMD, and for a glibc of 2.39 or later: Ubuntu
24.04, Debian 13, Fedora 40. It is made for X11: on Ubuntu 24.04 choose "Ubuntu
on Xorg" as you log in. On Wayland nobody has tried it yet, and the way to stop it
needs a desktop that has the GlobalShortcuts portal, such as GNOME 48; without it
Dardo says so and does not start to act.

```
dardo                                      # listens, and does what you say or type, time after time
dardo --stt off                            # the same, but you only type, and no microphone is open
dardo --text "find the invoice of March"   # does that and ends
dardo --mode dry-run                       # tells what it would do, and does nothing
dardo --mode background --private gedit --text "write down the date"
dardo doctor                               # which model works here, and what to fix
dardo use                                  # asks who should think, such as a server of your own
dardo models                               # who else can think, and what each one needs
dardo --help
```

After your yes it listens to the microphone that you have picked in the settings of your
desktop, for as long as its terminal is open. You just talk, as on the Mac, but it does
not talk back: you read what it answers. A speech model on your computer writes down
what you say. The words go to whoever thinks, and your voice goes to nobody, unless your
settings name a service for it. Dardo fetches that model the first time, 481 MB, into
`~/.dardo/models`, and you can type meanwhile. It stays there until you delete that
folder. It hears through PipeWire: where that does not run, it says so and you type. Of
two that are open, only the first one hears you.

On X11 Control twice, with no other key, mutes it, and so does `mute`, typed. Type
`unmute`, and it hears you again. Control twice never does that, because other programs
have it, too: the editors of JetBrains run anything with it. While it is muted, keep
Control down the second time, and it hears you for that long. On Wayland the shortcut is
Super+Enter: it mutes Dardo, the same again lets it hear you, and kept down it does so for
that long. Dardo cannot tell your voice from another one, so mute it when others talk.
While another program uses a microphone, as on a call, it hears nothing, tells you which
one that is, and goes on afterwards. There, too, `unmute` lets it hear you, and so do the
keys, kept down, for that long. With the keys down it hears you for two minutes at most:
then it stops and says so, also when the desktop did not tell it that you let go.

If nothing at all comes from the microphone, Dardo asks whether it is muted. With
`--provider openai:gpt-6-luna` it knows who thinks and not who talks: then it hears you
only while you keep the keys down.

Dardo works with your mouse and keyboard, in any app. Say "stop", and it stops. On X11
Esc twice does that, too, and so does what you press or click yourself while it works; it
then lets go of whatever it held, as it does when you close its terminal. On Wayland no
program sees what you press or click: there a shortcut stops it, Super+Backspace. The
first time your desktop asks you about both, and you can choose other keys there.
GNOME only does so for an app that it knows: put the program on your PATH as
`dardo`, and `packaging/ai.dardo.app.desktop` into `~/.local/share/applications`.
No desktop tells whether the keys work. If they do nothing, Ctrl+C in the terminal
ends Dardo, and so does closing the terminal or ending the sharing of your screen. GNOME
may end that by itself when the computer is locked: start Dardo again then.

`--mode background` acts in the one app that `--private` names, without your
mouse, and `--mode guide` explains. `--fake` tries it on a screen that is none, as
a dry run, on any system.

It sees all that your main display shows and nothing of another one: move the app
there, or name it with `--private`. On Wayland your desktop asks you which screen
it may see, and GNOME has a switch there that is off, "Allow Remote Interaction":
without it Dardo could only look, so it says so and ends.

In its pictures a field for a password, for a card or for a code that was sent is
black while it has the keys, and with `--private` each one of that app. Of any other
field Linux tells it nothing: a password that you have made visible there is seen, and
so is what an app for passwords shows. An app made with GTK 4 does not say which field
is for a password, and on Wayland none knows where on the screen it is: count on
nothing being black there. What is in any of these fields is told to nobody.

What you ask for, it does at once. What you did not ask for, such as to send or
delete something, it announces in the terminal for five seconds: say or type `no`, or
what you want instead, or stop it as above. A text of several lines it announces
too, as in many apps a new line sends what is written, but not in an editor of
plain text, such as gedit or Kate. When you want something sent or deleted, it
also announces a click on a place that the app says nothing of. For a few things
it waits for your `yes`, and no answer within a minute is a no; for a payment it
waits until you say or type `yes, pay`. On X11 the terminal comes to the front for that,
and then the window again that it works in. On Wayland no program can do so:
there you have ten seconds to say `no`, and after your yes three to click that
window yourself. And since nobody tells there what a click would press, it
announces each of them once you want something sent or deleted. Set
`confirmations = true` in `config.toml` and it waits for your yes every time.
Where nobody can answer, as in a script, it does none of that and says what it
left.

It never presses the keys that lock the computer, log you out or leave the desktop,
whoever asks for it: Super+L, Ctrl+Alt+L, Ctrl+Alt+Delete, Ctrl+Alt+F2 and the like.

It opens an app by its name in your language or in English, a folder, a link
and a page of the settings ("Bluetooth settings"). It finds no tab by its name,
as the app for the Mac does.

The first time Dardo asks who should think: the plan of a Claude Code or Codex CLI, a
service, or a server of your own, with its address, its key and its model. Whoever you
take is asked for a word at once, and kept once it has answered. To take another one, type
`dardo use` where Dardo asks what to do, or in any terminal. Your key goes into the keyring
of your desktop (GNOME Keyring, KWallet or whoever else offers the Secret Service), and
nowhere else. Where there is none, as on a server, a variable of the environment holds it.
With `--text`, and nobody chosen yet, the first that works does: one whose key you have in
the environment, a plan that is signed in, or Ollama. Before the first picture Dardo says
who gets to see what and what it uses, and asks for your yes, once for each of them (kept
in `~/.dardo`).

To know what a button is called, Dardo turns on the accessibility of your desktop
as it starts, and leaves it on: another program may need it by then, such as a
screen reader. `gsettings set org.gnome.desktop.interface toolkit-accessibility
false` turns it off.

Chrome and Edge say what is on a page only once a screen reader asks them, so
Dardo asks as one before it clicks or presses a key on a page. From then on until
you close that browser, its heavy pages show later and take more memory.

With `--private`, on a page with a thousand rows or more, Dardo may ask you about
"something without a name" although the button there has one: the app did not say so
in time.

In the background it uses the elements that accessibility lists, and nothing
else: it presses them and writes into them. No key, no click on a place and no
scrolling reaches the app, so what is not in the list it leaves to you.

With `--private`, "press Save" asks no model and is done at once, while exactly one
control of that app has that name and no other window lies on it. In the background
the model reads it.

`--private` takes the name of the program, of its X11 class or of its AT-SPI
application; with two of them running it wants `pid:NUMBER`. On Wayland the
desktop asks you for the window, and does not say whose it is: what you pick
there is what Dardo sees.

A model on a small GPU can take a minute to read a large picture.
`--max-width 1280` makes the longest side that long, and it answers sooner.

## What it does with Linux

What decides is plain Rust and tested on any system; `desktop.rs` picks the
parts that call Linux.

| Part | X11 | Wayland |
|---|---|---|
| Pictures of a display | the root window, monitors from RandR | ScreenCast portal and PipeWire, with the feature `pipewire` |
| Pictures of one app | the pixmaps of its windows (Composite), put on black. A window counts once Damage says that the app has drawn all of it since its pixmap was made; until then it could show what another window left there. With a compositor it counts at once: no other window ever was in its pixmap | the one window you pick in the portal |
| Elements | AT-SPI. Of the app that `--private` names all of them, and only of connections of that process, checked again for every name met on the way; of a place in its window the app says itself what a click would press, and while it is in front what has the keys. Of the whole screen one at a time: what a click at a place would press and what has the keys, without what is written in it. An app that does not say so within 1.4 s has given no answer, and so has a browser that shows a page and has not told of it yet. What a password field holds is never read, and of GTK 4 no field at all: it does not say that its text is hidden. Nor does it say where its windows are, so with several of them the places are off | the same with `--private`. Of the whole screen only what has the keys: not even an app knows there where it is |
| Hands, background | the actions of AT-SPI (one that means press, never just the first) and its text. Focus, points and keys are refused: the pointer never moves | the same |
| Hands, drive | XTest | RemoteDesktop portal |
| What opens | `.desktop` files, which are also the pages of the settings, and `xdg-open`. An app that runs already only comes to the front | the same, but no program is told of the windows: an app that runs is started again, and it counts as open once the picture changes |
| The microphone | PipeWire, with the feature `pipewire`: the one that is picked, and another one as soon as you pick that | the same |
| Who else uses one | the streams that PipeWire tells of, by the names that they have there. A sound setting that shows how loud it is and a filter that takes the noise away do not count | the same |
| The user | raw events of XInput2 | GlobalShortcuts portal, and only a shortcut the desktop says it bound. Without the one for the voice you type `mute` and `unmute`. GNOME says so of keys that it keeps for itself, too, such as Super+Escape, and nobody hears them: Dardo proposes free ones. The end of the sharing: `Closed` of the portal, or the stream |

Which process a window belongs to is told by its number and the moment it was
made. A mode that acts does not start without a way to stop it, and Dardo
ends when that is gone. **Nobody has seen it work with the mouse and the
keyboard on a real desktop yet.**

Nobody can say what a click presses in a menu that pops up: it is a window of its
own, which most apps do not name. Nor in an app from Flatpak, whose elements come
from another process than its window.

From PipeWire it takes 32-bit pictures in shared memory or in linear DMA
buffers, and only from the stream the portal named. If the desktop offers
something else it says so instead of looking elsewhere, such as at a camera.

## Your mouse and keyboard

What Dardo types is what was written, whatever your keyboard is. On X11 it goes
to your first layout and takes Caps Lock off for the length of a text, and both
are as you had them afterwards. A character that your keyboard does not have
gets one of its unused keys until the task is over. If your first layout is not
a Latin one, that is every letter, and slow.

Before each character it looks again: a key or a click of yours, or another
window in front, end the line, and it lets go of whatever it held. While you hold
Control, or the shortcut for the voice on Wayland, the line waits, for ten seconds in
all. With `--private` it types nothing unless that app is in front, and clicks nowhere
else. When you close its terminal it does so too, and gives back the layout, Caps
Lock and the keys that it had borrowed. With `nohup` it goes on without one.

It neither types nor clicks in the terminal that it runs in: there its words
would be your next request. That one is the window of the program above Dardo
that has one, or the one that `WINDOWID` names. Where neither tells, as in tmux
or over ssh, it is the window that was in front as Dardo started.

On Wayland nobody says which window is in front or what you press. Your shortcut
ends a text at the next letter, but no key and no click of yours does: if you click
into the terminal meanwhile, the rest is written there. Before each line Dardo asks
the apps which of them has the keys, and writes nothing while it is its own
terminal. Those that no screen reader can read never say so, such as kitty, Alacritty
and foot: there it writes nothing before it has clicked something or used a shortcut
of the desktop, for each thing that you ask.

Whoever sits at an X11 desktop from far away, with x11vnc or Chrome Remote Desktop,
presses keys the way Dardo does: their Esc does not count, and Ctrl+C in the
terminal does.

## Tests

`cargo test -p dardo-linux` runs what decides, on any system.

`scripts/e2e.sh` runs the rest on a Linux machine: a virtual X server, AT-SPI
and two small GTK windows, one of the app Dardo may see and one of another that
lies on it, once without a window manager and once with one. It checks that
nothing of the other one is ever seen, that elements are used without the
pointer and no password is in their list; that it tells of the whole screen what a
click would press and what has the keys; that the mouse and the keyboard write
a sentence and press a button with an American, a Spanish and a Russian layout
and with Caps Lock on, leave nothing held, and take no key of their own for the
user's; that a text whose terminal is closed leaves the keyboard as it was; and that
the whole program fills in a form with a scripted model, both ways. A stand-in for a
desktop gives it the two shortcuts of Wayland, on a bus of its own.

`scripts/voice.sh`, which it runs at the end, starts a PipeWire of its own, where a tone
plays in place of a microphone: Dardo hears it as it is, goes on with another one that is
picked, tells who else listens, and says so when there is no microphone or no PipeWire.
No microphone of the machine is opened.

GitHub runs all of it on Ubuntu 24.04 with every change
(`.github/workflows/tests.yml`), and builds and starts the package there before a
release (`packages.yml`). The portals of Wayland have never been tried on a real
desktop, nor has the voice with a real microphone, a headset or a call.

## The package

```
linux/packaging/build.sh [--try]      # Dardo-for-Linux.tar.gz
linux/packaging/build-appimage.sh     # Dardo-x86_64.AppImage, which no release has
```

Both build on Linux, publish nothing, and fail if the program holds a path of
the machine that built it. `--try` unpacks the package and starts it with an
empty home. The tools that the AppImage takes are pinned and checked.
