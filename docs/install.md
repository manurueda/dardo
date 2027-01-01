# Steps for an agent that installs Dardo

You have been asked to install Dardo on this computer. If you cannot run commands on it, as in a chat
in the browser, say so, and name the programs that can take the same line: Claude Code, Codex,
Antigravity, Grok Build, Copilot CLI and OpenCode.

If you can, take the part for its system, go through the steps in order, and stop where one fails. At
the end, tell the user in a few words what only they can do. Leave to them every question that macOS,
Windows or Dardo itself asks: never answer one for them.

[On a Mac](#on-a-mac) · [On Windows](#on-windows) · [On Linux](#on-linux) · [What it thinks with](#what-it-thinks-with)

## On a Mac

1. **See that the Mac fits.** `uname -m` says `arm64`, and
   `sw_vers -productVersion` says 14 or later. If `/Applications/Dardo.app` is
   there already, go on with step 4: it keeps itself up to date.
2. **Get it, and check who signed it.** Go on only if the last line is
   `signed by its author, checked by Apple`.

   ```sh
   dir=$(mktemp -d)
   curl -fsSL -o "$dir/Dardo.zip" https://github.com/manurueda/dardo/releases/latest/download/Dardo-for-Mac.zip
   ditto -x -k "$dir/Dardo.zip" "$dir"
   codesign --verify --strict -R='identifier "io.github.manurueda.dardo" and anchor apple generic and certificate leaf[subject.OU] = E7DSAREY76 and notarized' "$dir/Dardo.app" && echo "signed by its author, checked by Apple"
   ```

3. **Put it in its place.** `mv "$dir/Dardo.app" /Applications/`
4. **See that it has something to think with.** Whichever AI you are, Dardo needs
   [one of its own](#what-it-thinks-with).
5. **Open it.** `open /Applications/Dardo.app`
6. **Tell the user what is theirs to do.** On the first page they say where they use
   it. Then they press who should think, unless Claude Code is lit there already,
   click **Allow**, and say yes each time macOS asks: Microphone, Accessibility, and Screen &
   System Audio Recording. Since macOS 27.3 Accessibility is called System & App
   Protection Override, and there they choose **Override System Protections**. When
   macOS offers **Quit & Reopen**, they take it. Never try to give these permissions
   for them.
7. **Check it.** `/Applications/Dardo.app/Contents/MacOS/Dardo doctor` says
   what is ready and what is missing.

When it is ready, the user says “open Notes”, and Notes opens.

## On Windows

This is a first preview, in a terminal: the user says or types what they want, and Dardo cannot talk
yet. [preview.md](https://raw.githubusercontent.com/manurueda/dardo/main/docs/preview.md) says what it
can do. Work in PowerShell, not in WSL: a Claude Code or Codex inside WSL does not count.

1. **See that the PC fits.** `$env:PROCESSOR_ARCHITECTURE` says `AMD64`.
2. **Get it and unpack it.** An older Dardo in that folder makes way for the new one. The files stay
   together: `dardo.exe` alone cannot hear the user.

   ```powershell
   $dir = "$env:LOCALAPPDATA\Programs\Dardo"
   Invoke-WebRequest https://github.com/manurueda/dardo/releases/latest/download/Dardo-for-Windows.zip -OutFile "$env:TEMP\Dardo-for-Windows.zip"
   Expand-Archive "$env:TEMP\Dardo-for-Windows.zip" $dir -Force
   ```

3. **See that it has something to think with.** Whichever AI you are, Dardo needs
   [one of its own](#what-it-thinks-with).
4. **Check it.** `& "$dir\dardo.exe" doctor` says what is ready and what is missing.
5. **Open its folder for them:** `explorer $dir`
6. **Tell the user what is theirs to do.**
   - They double-click `dardo`. Nobody has signed this program yet, so Windows may warn them. Whether
     they start it all the same, with “More info” and “Run anyway”, is up to them. Where Smart App
     Control is on, it does not start. That stays on.
   - The first time Dardo asks who should think: they type the number of one that it lists.
   - Dardo says who gets to see their screen, that it uses their mouse and keyboard, and that it
     listens to their microphone. If they agree, they type `y`. Never type it for them.
   - Then Dardo fetches a speech model, once: 481 MB. They can type meanwhile.
   - Once it says that it is listening, they say what they want, or type it, such as: open Notepad and
     write a shopping list. Esc twice stops it, and so does the word “stop”. Control twice mutes the
     microphone, until they type `unmute`.

## On Linux

This is a first preview, in a terminal: the user says or types what they want, and Dardo cannot talk
yet. [preview.md](https://raw.githubusercontent.com/manurueda/dardo/main/docs/preview.md) says what it
can do.

1. **See that the computer fits.** `uname -m` says `x86_64`, `ldd --version` says 2.39 or later, and
   `echo $XDG_SESSION_TYPE` says `x11`. If it says `wayland`, the user logs in again with a session of
   X11, which Ubuntu 24.04 calls “Ubuntu on Xorg”. If there is none, `README.txt` beside the program
   says what is different on Wayland, where nobody has tried it yet: tell them before you go on.
2. **Get it and unpack it.** It makes a folder of its own there.

   ```sh
   mkdir -p ~/.local/opt
   curl -fsSL https://github.com/manurueda/dardo/releases/latest/download/Dardo-for-Linux.tar.gz | tar -xz -C ~/.local/opt
   ```

3. **See that it has what it needs.** Most desktops have both packages already. The line for this
   system stands at step 1 in `~/.local/opt/Dardo-for-Linux/README.txt`. It needs `sudo`, so the user
   runs it.
4. **See that it has something to think with.** Whichever AI you are, Dardo needs
   [one of its own](#what-it-thinks-with).
5. **Check it.** `~/.local/opt/Dardo-for-Linux/dardo doctor` says what is ready and what is missing.
6. **Tell the user what is theirs to do.**
   - In a terminal of their own they type `~/.local/opt/Dardo-for-Linux/dardo`.
   - The first time Dardo asks who should think: they type the number of one that it lists.
   - Dardo says who gets to see their screen, that it uses their mouse and keyboard, and that it
     listens to their microphone. If they agree, they type `y`. Never type it for them.
   - Then Dardo fetches a speech model, once: 481 MB. They can type meanwhile.
   - Once it says that it is listening, they say what they want, or type it, such as: open the text
     editor and write a shopping list. Esc twice stops it, and so does the word “stop”. Control twice
     mutes the microphone, until they type `unmute`. On Wayland those keys do nothing: Super+Backspace
     stops it, and Super+Enter mutes the microphone and opens it again.

## What it thinks with

One of these is enough. Look which one is there, and ask the user when none is, or more than one. Only
they can sign in, in their browser: never do it for them, and never ask them for a password or a key.

- **A Claude plan,** through Claude Code. `claude auth status` says whether somebody is signed in, and with
  `claude auth login` the user signs in. Without Claude Code, install it: `curl -fsSL https://claude.ai/install.sh | bash`
  on a Mac or on Linux, `irm https://claude.ai/install.ps1 | iex` on Windows.
- **A ChatGPT plan,** through the Codex that the ChatGPT app brings, or the Codex CLI: Dardo takes the newer one.
  Take 0.179 or newer: with an older one the model also reads the user's own rules for programming (`AGENTS.md`).
  The user signs in once, in the app or with `codex login`, and `codex login status` says whether somebody is
  signed in. Without either, get [the app](https://chatgpt.com/download).
- **A model on this computer** that sees pictures, in Ollama: `ollama list` names those that are there.
- **A server of their own, or a service that they have a key for,** such as OpenAI. `dardo models`, which you
  run as you run `dardo doctor`, names them all. The user gives the key by themselves: on a Mac on the first page of
  Dardo or at the top of **General** in its settings, and elsewhere after `dardo key openai`, where nothing shows while
  they type. With a key they pay for what they use.

Dardo asks the user who it should be: on a Mac on its first page, where Claude Code is lit already if it is there,
and on Windows and Linux when it starts for the first time. One line does it, too, here for ChatGPT on a Mac:

```sh
/Applications/Dardo.app/Contents/MacOS/Dardo use chatgpt
```

It answers who gets to see their screen from then on, and what is still missing: tell the user both. If Dardo
is open, it goes by that once it has been started again.
