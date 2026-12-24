Dardo for Linux, a preview: say what to do, and see it done on your computer.

Start it in a terminal:  ./dardo      What else it can do:  ./dardo --help
It uses your mouse and keyboard, and Esc twice stops it. It thinks with a
model of yours; which ones it finds here:  ./dardo doctor

It runs on Ubuntu 24.04, Debian 13, Fedora 40 or later, on Intel and AMD, with
  Ubuntu, Debian   sudo apt install libpipewire-0.3-0t64 at-spi2-core
  Fedora           sudo dnf install pipewire-libs at-spi2-core
  Arch             sudo pacman -S libpipewire at-spi2-core
  openSUSE         sudo zypper install libpipewire-0_3-0 at-spi2-core

It is made for X11. Nobody has tried it on Wayland yet, where your desktop asks
you to confirm a shortcut that stops it. GNOME can since version 48: on Ubuntu
24.04 choose "Ubuntu on Xorg" as you log in. And it wants to know the app:
  sudo install dardo /usr/local/bin/
  install -Dm644 -t ~/.local/share/applications ai.dardo.app.desktop
