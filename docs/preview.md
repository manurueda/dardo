# Try Dardo on Windows or Linux

This is a first preview: Dardo in a terminal. You say or type what you want, and it does it with your
mouse and keyboard. Tests try each change in real windows, but **nobody has told us yet how
it does on a desktop of their own, or with a microphone of their own**. Stay with it while it works, and
[tell us](https://github.com/manurueda/dardo/issues) what went wrong.

1. Get [Claude Code](https://claude.com/claude-code) for the terminal, start it once and sign in.
   It does the thinking, and needs a paid Claude plan. On Windows one inside WSL does not count.
   You do not want it? Codex, an API key, Ollama or [a server of your own](#a-model-of-your-own) will do.
   [How well each did](models.md) has been measured for Claude only.
2. Get `Dardo-for-Windows.zip` or `Dardo-for-Linux.tar.gz` from the
   [releases](https://github.com/manurueda/dardo/releases), and unpack it.
   On Windows leave its files together: `dardo.exe` alone cannot hear you.
3. **Windows:** double-click `dardo`. Nobody has signed it yet, so Windows warns you: click "More
   info", then "Run anyway". Where Smart App Control is on, it does not start.
   **Linux** (Intel or AMD; Ubuntu 24.04, Debian 13, Fedora 40 or newer): log in with X11, which
   Ubuntu 24.04 calls "Ubuntu on Xorg". Install the two packages that `README.txt` names, and type
   `./dardo`. Nobody has tried Wayland, where you stop it in another way: read `README.txt` first.
4. The first time it asks who should think. Type the number of one that it lists and press Enter. The
   last one is a server of your own.
5. It asks for your yes, because pictures of your main screen go to whoever thinks, because it uses your
   mouse and keyboard, and because it listens to your microphone. If you agree, type `y` and press Enter.
   Then it fetches a speech model, once: 481 MB. You can type meanwhile. While it listens, Dardo takes
   about 1 GB of memory.
6. When it says that it is listening, say what you want, or type it, such as: open Notepad and write a
   shopping list.

**To stop it,** press Esc twice, say “stop”, or click or press any key while it works. `exit` ends it.
Before it sends or deletes something that you did not ask for, it tells you for five seconds: say `no`,
or type it, and it does not. A payment waits until you say or type `yes, pay`.

**To mute it,** press Control twice, or type `mute`. Type `unmute`, and it listens again. On Wayland the
keys are Super+Enter, for both. While you are in a window that runs as administrator, such as the Task
Manager, Windows shows Dardo no keys, neither Control nor Esc: click another window first. While another
program uses the microphone, as on a call, Dardo hears nothing. It cannot tell your voice from another one,
so mute it when others talk. `dardo --stt off` never listens.
**What you say** is written down on your own computer: the words go to whoever thinks, and your voice to
nobody, unless your settings name a service for it.

**It cannot yet** talk back, so you read what it answers. Nor can it draw a picture, see a second screen, go to
a tab by its name or update itself.

## A model of your own

Dardo asks who should think as it starts for the first time, and from then on that one does. If you used
an earlier version, it goes on with the one that you agreed to there. To take another one, type `dardo use`
where it asks what it should do, and it asks you again.

The list has the plans that Dardo can use, the services that it has a key for, the servers that run on your
computer, and at the end a server of your own. Any other service takes its name, such as `openrouter`, and
Dardo asks for your key. Nothing shows while you paste it, and it goes into the Credential Manager of Windows
or into the keyring of your Linux desktop, and into no file of Dardo.

**A server of your own** will do if it speaks the API of OpenAI and its model sees pictures: Dardo works
from what is on your screen. Dardo asks for its address, its key and the name of its model, and tries them
at once: it shows the model a picture of one colour and asks which. If something is wrong you read what it is,
such as a key that the server does not take or a model that sees nothing, and are asked for that again. It
keeps none of it before the server has answered. With a server of your own, Claude Code is not used.

- The address has to begin with `https://`, unless the server runs on the same computer: others on the way
  could read your screen. To one in your own network a tunnel leads, such as
  `ssh -L 8000:localhost:8000 you@that-computer`, and then its address is `http://localhost:8000/v1`.
  Dardo says then that your screen goes to the server at localhost: where that hands it on to, it cannot know.
- What Dardo tells a model is long: give yours a context length of 20,000 or more. Many servers give 4,096,
  and with Ollama Dardo sees to it by itself.
- Leave out the key if it needs none.

How well Dardo does depends on the model, and how large it has to be nobody has measured. With one of four
billion parameters, `qwen3-vl:4b-instruct`, ask for one step at a time and look whether it is done. Tell us which
one you took.

**In one line.** Open a terminal in the folder where you unpacked Dardo (on Windows: type `cmd` where that
folder shows its address, and press Enter). On Linux each line begins with `./dardo`:

```
dardo use openai-compatible:MODEL --at https://your-server/v1
dardo key openai-compatible
```

`MODEL` is the name that your server gives it. The key goes to that address alone: if you name another one
later, here or in your settings file, Dardo asks for the key of that one. `dardo use` alone asks you as
above, `dardo models` lists everybody who can think and what each one needs, and `dardo doctor --ping` asks the
model for a word.

The same can be said with variables, which count before what you chose there:
`DARDO_PROVIDER=openai-compatible:MODEL`, `DARDO_OPENAI_COMPATIBLE_BASE_URL` and
`OPENAI_COMPATIBLE_API_KEY`. On Windows `setx NAME "value"` sets one for every window that you open after
that, so open a new Command Prompt and start Dardo there. On Linux `export NAME=value` sets it for the
terminal that you are in.
