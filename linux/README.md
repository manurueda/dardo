# Dardo for Linux

One program, for the terminal, on X11 and on Wayland. The brain is part of
it: nothing else has to run, and it opens no port.

`Dardo-for-Linux.tar.gz` holds the program, how to start it and which packages
it needs. It is for Intel and AMD, and for a glibc of 2.39 or later: Ubuntu
24.04, Debian 13, Fedora 40. On Wayland the way to stop it needs a desktop that
has the GlobalShortcuts portal, such as GNOME 48; without it Dardo says so and
does not start to act. On Ubuntu 24.04 choose "Ubuntu on Xorg" as you log in.

```
dardo                                      # asks you what to do, time after time
dardo --text "find the invoice of March"   # does that and ends
dardo --mode background --private gedit --text "write down the date"
dardo --help
```

Dardo works with your mouse and keyboard, in any app. `--mode dry-run` only
tells what it would do. `--mode background` acts in the one app that
`--private` names, without your mouse, and `--mode guide` explains. `--fake`
tries it on a screen that is none, as a dry run, on any system.

What you ask for, it does at once. What you did not ask for, such as to send or
delete something, it announces in the terminal for five seconds: type `no`,
type what you want instead, or stop it as below. For a few things, such as a
payment, it waits for your `yes`, and no answer within a minute is a no. On X11
the terminal comes to the front for that, and then the window again that it
works in. On Wayland no program can do so: after your yes you have three
seconds to click that window yourself. Set `confirmations = true` in
`config.toml` and it waits for your yes every time. Where nobody can answer, as
in a script, it does none of that and says what it left.

It opens an app by its name in your language or in English, a folder, a link
and a page of the settings ("Bluetooth settings"). It finds no tab by its name,
as the app for the Mac does.

Whoever names no model gets the first that works: a key in the environment,
the Claude or ChatGPT plan of a Claude Code or Codex CLI that is signed in, or
Ollama. Before the first picture Dardo says who gets to see what and what it
uses, and asks for your yes, once for each of them (kept in `~/.dardo`). Esc
twice stops everything on X11. On Wayland no program sees your keys, so your desktop asks
you to confirm a shortcut for that (Super+Esc, if you leave it). GNOME only
does so for an app that it knows: put the program on your PATH as `dardo`,
and `packaging/ai.dardo.app.desktop` into `~/.local/share/applications`.

In the background it uses the elements that accessibility lists, and nothing
else: it presses them and writes into them. No key, no click on a place and no
scrolling reaches the app, so what is not in the list it leaves to you.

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
| Elements | AT-SPI, only with `--private`, and only of connections of that process, checked again for every name met on the way. What a password field holds is never read, and of GTK 4 no field at all: it does not say that its text is hidden. Nor does it say where its windows are, so with several of them the places are off | the same |
| Hands, background | the actions of AT-SPI (one that means press, never just the first) and its text. Focus, points and keys are refused: the pointer never moves | the same |
| Hands, drive | XTest | RemoteDesktop portal |
| What opens | `.desktop` files, which are also the pages of the settings, and `xdg-open`. An app that runs already only comes to the front | the same, but no program is told of the windows: an app that runs is started again, and it counts as open once the picture changes |
| The user | raw events of XInput2 | GlobalShortcuts portal, and only a shortcut the desktop says it bound |

Which process a window belongs to is told by its number and the moment it was
made. A mode that acts does not start without a way to stop it, and Dardo
ends when that is gone. **Nobody has seen it work with the mouse and the
keyboard on a real desktop yet.**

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
window in front, end the line, and it lets go of whatever it held. With
`--private` it types nothing unless that app is in front, and clicks nowhere
else.

It neither types nor clicks in the terminal that it runs in: there its words
would be your next request. That one is the window of the program above Dardo
that has one, or the one that `WINDOWID` names. Where neither tells, as in tmux
or over ssh, it is the window that was in front as Dardo started.

Two things it cannot tell. On Wayland nobody says which window is in front or
what you press: there it types nothing before its first click, and only the
shortcut stops it. And whoever sits at an X11 desktop from far away, with x11vnc
or Chrome Remote Desktop, presses keys the way Dardo does: their Esc does not
count, and Ctrl+C in the terminal does.

## Tests

`cargo test -p dardo-linux` runs what decides, on any system.

`scripts/e2e.sh` runs the rest on a Linux machine: a virtual X server, AT-SPI
and two small GTK windows, one of the app Dardo may see and one of another that
lies on it, once without a window manager and once with one. It checks that
nothing of the other one is ever seen, that elements are used without the
pointer and no password is in their list; that the mouse and the keyboard write
a sentence and press a button with an American, a Spanish and a Russian layout
and with Caps Lock on, leave nothing held, and take no key of their own for the
user's; and that the whole program fills in a form with a scripted model, both
ways.

GitHub runs all of it on Ubuntu 24.04 with every change
(`.github/workflows/tests.yml`), and builds and starts the package there before a
release (`packages.yml`). The portals of Wayland have never been tried on a real
desktop.

## The package

```
linux/packaging/build.sh [--try]      # Dardo-for-Linux.tar.gz
linux/packaging/build-appimage.sh     # Dardo-x86_64.AppImage, which no release has
```

Both build on Linux, publish nothing, and fail if the program holds a path of
the machine that built it. `--try` unpacks the package and starts it with an
empty home. The tools that the AppImage takes are pinned and checked.
