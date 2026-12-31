Dardo for Linux, a first preview.

You say or write what you want done, and Dardo does it on your computer, with
your mouse and your keyboard. It is new, and you are one of the first to try it.
So stay with it while it works.

What you need: a computer with a processor of Intel or AMD, and Ubuntu 24.04,
Linux Mint 22, Debian 13, Fedora 40 or anything newer. Older ones cannot start
it: ldd --version has to say 2.39 or more. And Claude Code, which does the
thinking, with a Claude plan that includes it. https://claude.com/claude-code
says how to get it: start it once and sign in. Instead of it, a server of your
own can think, or a service that you have a key for.

1. Open a terminal in this folder and install what Dardo sees and hears with.
   Most desktops have it already.

   Ubuntu, Mint, Debian   sudo apt install libpipewire-0.3-0t64 at-spi2-core
   Fedora                 sudo dnf install pipewire-libs at-spi2-core
   Arch                   sudo pacman -S libpipewire at-spi2-core
   openSUSE               sudo zypper install libpipewire-0_3-0 at-spi2-core

2. Type this, and it says x11 or wayland:  echo $XDG_SESSION_TYPE
   Dardo is made for X11. Nobody has tried it on Wayland yet. If it says
   wayland, log out and choose a session with X11, where there is one: on
   Ubuntu 24.04 it is "Ubuntu on Xorg", behind the wheel where you type your
   password. If there is none, read "On Wayland" below first.

3. Start it:  ./dardo
   The first time it asks who should think: type the number in front of Claude
   Code, or that of your own server, and press Enter. Of a server it asks you
   for the address, the key and the model, and tells you at once whether that
   works.

4. It says who gets to see your screen, that it listens to your microphone, and
   that it uses your mouse and your keyboard. If you agree, type y and press
   Enter. Then it fetches what it needs to understand you, once: 481 MB. You
   can type meanwhile.

5. It says when it is listening. Say what you want, such as: open the text
   editor and write a shopping list. Or type it and press Enter.

To stop it, press Esc twice, or say: stop. A click or a key of yours stops it,
too, while it works. To end it, type exit and press Enter, or close its
terminal.

What it does is written in its terminal. Before it does something that you did
not ask for, such as sending a message, it tells you there for five seconds: if
you do not want that, say no, or type it and press Enter. For a payment it waits
until you say or type: yes, pay

It listens as long as its terminal is open, but not while another program uses
the microphone, as on a call. Press Ctrl twice and it hears nothing, until you
type: unmute. It cannot tell your voice from another one, so mute it when others
talk. What you say is written down on this computer, and your voice goes to
nobody. Dardo does not talk: you read what it answers.

It sees all that is on your main screen, and nothing on a second one. Close
what nobody else should see before you start it.

To know what a button is called, Dardo turns on the accessibility of your
desktop, and it stays on. This turns it off again:
   gsettings set org.gnome.desktop.interface toolkit-accessibility false

On Wayland no program sees what you press or click. So there
- a shortcut stops it: Super+Backspace. Super is the Windows key. The first time
  your desktop asks you about it, and you can choose other keys there. Esc does
  nothing, nor does a click. If your shortcut does nothing either, press Ctrl+C
  in its terminal, close the terminal or end the sharing of your screen: each of
  these ends Dardo. GNOME may end the sharing by itself when the computer is
  locked: start Dardo again then.
- Super+Enter mutes the microphone, and Ctrl does nothing. Your desktop asks you
  about it together with the other one.
- your desktop has to have such shortcuts. GNOME has them since version 48, for
  programs that it knows. So do this first, and then start it with: dardo
     sudo install dardo /usr/local/bin/
     install -Dm644 -t ~/.local/share/applications ai.dardo.app.desktop
- your desktop asks you which screen Dardo may see. If it has a switch there,
  "Allow Remote Interaction", turn it on: without it Dardo cannot click or type.
- its terminal does not come to the front when it asks you something: look at it
  now and then. You have ten seconds to type no. After a yes you have three to
  click the window that it works in.

If it does not start and names libpipewire, do step 1. If it says that nothing
can think for it, ./dardo doctor tells you what to do about that.

To let another model think, type this where Dardo asks what it should do, and
press Enter: dardo use

What it fetched stays on your computer when you delete Dardo. It is in this
folder, and you can delete that, too: ~/.dardo/models

What it can do and what is missing: https://github.com/manurueda/dardo/tree/main/linux
To tell us what went wrong, click "Issues" at the top of that page.
