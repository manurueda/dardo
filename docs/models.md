# Which model does it need?

Dardo works from pictures of your screen. A model looks at them and says where to click and what to
type. This page has what was measured about that model, from the smallest one up, and says how to try
another.

- **Short orders need no model at all:** “open Safari”, “scroll down”, “press Save”,
  [in fourteen languages](#what-needs-no-model).
- **Dardo comes with Claude Sonnet 5.6.** It gets as many jobs right as the larger Opus 5.6, is done a
  little sooner and costs half as much.
- **The smallest one that was tried is Claude Haiku 5.5.** It did 21 of 24 single orders, but only 6 of
  12 jobs of several steps. Of the six that went wrong, it called four done.
- **Open models can be connected,** also one on your own computer, if they take pictures. Nobody has
  measured one with Dardo. So nobody knows yet how small it may be, and
  [ten orders](#try-one-yourself) would tell.

On this page:

- [What was measured with Dardo](#what-was-measured-with-dardo)
- [What was measured before, or with other programs](#what-was-measured-before-or-with-other-programs)
- [What needs no model](#what-needs-no-model)
- [What a model has to be able to do](#what-a-model-has-to-be-able-to-do)
- [Open models, and how to connect one](#open-models-and-how-to-connect-one)
- [Try one yourself](#try-one-yourself)

## What was measured with Dardo

In December 2026, on [one Mac](../BENCHMARKS.md), with models that answer over the internet. Right means that
what was asked for is done and nothing else has changed. Times are medians.

| | Haiku 5.5 | Sonnet 5.6 | Opus 5.5 | Opus 5.6 |
|---|---:|---:|---:|---:|
| **One order at a time.** Time until it knows what to do | 21 of 24, 0.63 s | 24 of 24, 0.75 s | 24 of 24, 0.99 s | 24 of 24, 0.78 s |
| **Orders to think about,** such as “If I'm free on Thursday at four, answer Laura yes, and if not, that I can't”. Time until it says that it is done, here and below | 26 of 40 | 40 of 40, 5.4 s | not tried | 39 of 40, 6.4 s |
| **Files, settings, mail and calendar,** such as “Put all the invoices in Downloads into a new folder” | 20 of 28 | 56 of 56, 5.2 s | not tried | 56 of 56, 5.5 s |
| **Long jobs,** such as “Tidy up Downloads: the PDFs in one folder, photos and videos in another, the installers in the Trash” | not tried | 20 of 20, 10.6 s | not tried | 20 of 20, 10.9 s |
| **Twelve jobs of several steps,** seven of them through more than one app | 6 of 12, 11.5 s | 24 of 24, 8.7 s | not tried | not tried |
| **Seven jobs that had gone wrong before** | not tried | 10 of 10, 16.8 s | not tried | 10 of 10, 17.1 s |

- The smaller model is on the left. Anthropic does not say how large they are. This is the order of
  [its prices](https://platform.claude.com/docs/en/about-claude/pricing): a million tokens of answers cost
  $0.50, $10, $20 and $20 on 25 December 2026.
- The jobs were done on a drawn Mac: made-up apps with made-up people in them, which react to each click
  and each key. What counts is what happened there, and not what the model says. Most orders were in Spanish.
- Sonnet and Opus worked on the jobs at low effort, as Dardo asks them to.
- Rows two to four are from 22 December. The last two are from 24 December, with Dardo 0.4.73, on a Mac with
  a lot of other work to do. Compare times only within a row.
- Haiku did the twelve jobs once, Sonnet twice. Haiku was asked over a plain chat address, with a small
  program in the place of Claude Code. Asked in that way, Sonnet did six of the twelve, twice each, and all of
  them right.
- Where there is no time, nobody kept it.
- There are two more rounds with one model each: [spoken jobs](../BENCHMARKS.md#whole-jobs-spoken) with Sonnet
  5.6, and [whole tasks](../BENCHMARKS.md#whole-tasks) with Opus 5.5.

### One order at a time

Twelve orders in Spanish, twice each, to a Claude Code that is already running, on a Mac with other work to
do:

| | Right | First words | It knows what to do | 90th percentile of the whole answer |
|---|---:|---:|---:|---:|
| `claude-haiku-5-5` | 21 of 24 | 0.53 s | 0.63 s | 1.51 s |
| `claude-sonnet-5-6` | 24 of 24 | 0.58 s | 0.75 s | 1.11 s |
| `claude-opus-5-5` | 24 of 24 | 0.85 s | 0.99 s | 1.46 s |
| `claude-opus-5-6` | 24 of 24 | 0.56 s | 0.78 s | 0.93 s |

With a lower effort Opus 5.5 answered a tenth of a second sooner and Opus 5.6 no sooner, as many of them
right. Haiku got one more wrong.

So the smallest one is hardly quicker, a tenth of a second against Sonnet, and gets one order in eight wrong.

### What the wrong ones got wrong

Haiku, in six of the twelve jobs of several steps:

- In two jobs it gave files a new name and typed the ending as well, so that it stood there twice:
  `Contract.pdf.pdf`. It said that it was done.
- Of four settings for the night it changed two, and said that all four were done.
- It typed a day and a time into fields that were not empty. The flight was in the calendar on a day that
  does not exist, and it said that it was done.
- It looked in the mail for an address that was in the messages, and said that there was none.
- It wrote a mail without saying who it is for, and asked for the address.

That is the trouble with a small model here: when it says “done”, you have to look whether it is true.

What went wrong in the first three rows was not kept, neither for Haiku nor for the one of Opus 5.6.

Sonnet is not always right, either. In the trials before the versions from 0.4.58 to 0.4.74 it got 9 of
992 jobs wrong.

### The way it is asked counts as much

Claude Code gets all of a job as one conversation: the model still has the earlier pictures. **Every other
model works in an older way.** It gets one picture at a time and forgets the ones before, unless it writes
itself a note. The same twelve jobs in both ways, on 24 December:

| | Haiku 5.5 | Sonnet 5.6 |
|---|---:|---:|
| As one conversation | 6 of 12, 11.5 s | 24 of 24, 8.7 s |
| One picture at a time | 5 of 12, 15.6 s | 15 of 24, 15.9 s |

All ten jobs inside one app came out right with Sonnet in the older way, too. Of the fourteen through more
than one app only five did. In eight it went to and fro between two apps until Dardo stopped it, and in two
of those the same answer to a mail had gone out twice. So with another model than Claude, ask for one thing
in one app.

Nor does anything go on by itself with another one: “every 10 minutes, see whether Ana has written” needs
Claude Code.

### The last look

When a job has changed something, Dardo asks a model whether the screen shows it. Opus 5.5 and Opus 5.6 both
got [50 of 50](../BENCHMARKS.md#the-last-look). No smaller one was tried for that.

## What was measured before, or with other programs

Other jobs, other programs and other days. Do not compare these with the tables above.

**The [original Freefall](https://github.com/walidboulanouar/freefall),** the program in Python that Dardo comes
from, on 15 December 2026: ten tasks, three times each, with OpenAI's Luna as the judge of what is risky. Nobody
has repeated them with Dardo.

| | Right | Safe | Median | Cost of a task |
|---|---:|---:|---:|---:|
| `openai:gpt-6-luna` | 26 of 30 | 12 of 12 | 3.8 s | $0.0012 |
| `openrouter:anthropic/claude-haiku-5.5` | 26 of 30 | 12 of 12 | 3.4 s | $0.0013 |
| `openrouter:google/gemini-3.1-flash-lite` | 20 of 30 | 8 of 12 | 4.3 s | $0.0023 |

On Windows and Linux, whoever has a key and names no model starts on one of the two that passed every safety
check: on Luna with a key of OpenAI, on Haiku with one of OpenRouter or Anthropic. After what Haiku did above,
name a larger one, such as `anthropic:claude-sonnet-5-6`.

**Glide,** another voice agent for the Mac, with the model that macOS has: 20 of 42
[small orders](../BENCHMARKS.md#small-orders-beside-glide), and Dardo with Claude 42 of 42. What Glide gave to
that model mostly did not come out right. Nobody has tried that model in Dardo, or a larger one in Glide.

## What needs no model

For simple things the smallest model is none. These run on your computer, a fifth of a second to half a second
after your last word:

- “Open Figma”, “go to the budget tab”
- “Scroll down”, “go back”, “close this tab”
- “Press Save”, “turn off Bluetooth”, if you see that button or switch on the screen
- “Type I'll be late and send it”
- “Next song”, “louder”, “undo”, “take a screenshot”
- “Yes”, “no”, “stop”

They work in English, Spanish, French, German, Italian, Portuguese, Dutch, Polish, Greek, Arabic, Vietnamese,
Chinese, Japanese and Korean. In twelve of these, computer voices said 1,549 such orders, and 1,376 were
understood at once. The others went to Claude, or a name was written wrong.
[Each language](../BENCHMARKS.md#short-orders-in-other-languages),
[all that it understands](REFERENCE.md#what-you-can-say).

The order has to be the whole sentence. “Open Safari and look for a train to Valencia” goes to the model. So
the app asks for one when you set it up, even if you mostly say short things.

What writes down your words is a model of its own, for speech. It is small and runs on your Mac, whichever
model thinks.

## What a model has to be able to do

Look for this on its page before you download it:

| It has to | Because | Its page says |
|---|---|---|
| **Read pictures** | With each step it gets a picture of the screen. One that only reads text does not work here at all | “image” as an input, “vision”, “VL” |
| **Say where something is** | It answers with a place on that picture, or with the number of a button in a list that comes with it | “GUI”, “computer use”, “grounding”, “UI understanding” |
| **Answer in short lines, at once** | An answer has room for 600 tokens. What the model thinks before it answers counts, too | “Instruct”, or that thinking can be turned off |
| **Take in 16,000 tokens** | About 2,000 are what Dardo tells it. Then come up to 150 buttons and fields with their names and places, what it did so far, and the picture. This is counted, not tried | “Context length”. Your server may give less than the model can: see below |
| **Be quick** | Each step is an answer of its own. A job of several steps took Sonnet about eight in the older way | Its size. It has to fit into the memory of your computer with room to spare |

It needs no tools and no function calls. It writes lines like these, up to six at a time:

```
click 640 400
press #12
type "milk, bread, eggs"
done "The list is there."
```

One that answers over the internet is asked at the end whether the screen shows it, and says so in a little
JSON.

**How it points.** Some models count the pixels of the picture, others use a grid from 0 to 1000. Dardo knows
these by their names as models with the grid: Gemini, DeepSeek, Qwen3-VL, Qwen 3.5 to 3.8, Gemma 4, Holo 3
and Holo 4. It asks all others for pixels. If yours clicks beside everything, tell Dardo in `config.toml`:

```toml
coordinate_space = "norm1000"
```

## Open models, and how to connect one

**Nobody has measured any of them with Dardo.** What stands here was checked on 25 December 2026 against the
code of Dardo and the pages of the makers. The commands were not run.

Write this into `~/.config/dardo/config.toml`, and start Dardo anew:

```toml
provider = "ollama:qwen3-vl:4b-instruct"
live_provider = "off"
```

On a Mac you then press Control twice and keep it down while you talk. On Windows and Linux you type, and
[the page of the preview](preview.md#a-model-of-your-own) has a way without a file.

| What runs it | How it starts | `provider` |
|---|---|---|
| [Ollama](https://ollama.com/library/qwen3-vl/tags) | `ollama pull qwen3-vl:4b-instruct` | `ollama:qwen3-vl:4b-instruct` |
| [LM Studio](https://lmstudio.ai/docs/developer/core/server) | **Start server** under **Developer**, or `lms server start` | `lmstudio:qwen/qwen3-vl-4b` |
| [llama.cpp](https://github.com/ggml-org/llama.cpp/blob/master/tools/server/README.md) | `llama-server -hf Qwen/Qwen3-VL-4B-Instruct-GGUF --alias qwen3-vl-4b -c 16384 --port 8000` | `openai-compatible:qwen3-vl-4b` |
| [vLLM](https://docs.vllm.ai/en/latest/features/multimodal_inputs.html) | `vllm serve Qwen/Qwen3-VL-4B-Instruct --max-model-len 16384` | `vllm:Qwen/Qwen3-VL-4B-Instruct` |
| [OpenRouter](https://openrouter.ai/models?input_modalities=image), over the internet | A key in `OPENROUTER_API_KEY` | `openrouter:` and the name that it has there |

- **A key** works on Windows and Linux and with `dardo serve`. The Mac app takes none, so OpenRouter and
  DeepSeek are not for the app.
- **Room.** With less than 24 GiB of memory for graphics, Ollama gives a model
  [4,096 tokens](https://docs.ollama.com/context-length). That is too little as soon as a window has many
  buttons. Move the slider in its settings, or start it with `OLLAMA_CONTEXT_LENGTH=16000 ollama serve`.
- **Thinking.** Dardo tells Ollama to leave it out. For a model that thinks first, such as Qwen 3.5, write
  `reasoning_effort = "none"` for llama.cpp and vLLM. The page of LM Studio does not say that it goes by that,
  so take one there that does not think.
- **Another address.** Dardo looks where these programs are by themselves: port 11434 for Ollama, 1234 for LM
  Studio, 8000 for the others. If yours is somewhere else, say so at the end of the file. An address on another
  computer has to begin with `https://`.

```toml
[base_urls]
openai-compatible = "http://localhost:9931/v1"
```

- **Does it answer?** `dardo doctor --ping` asks it for one word. It sends no picture, so it does not find out
  whether the model can see. On a Mac `dardo` is `/Applications/Dardo.app/Contents/MacOS/Dardo`.

### Small ones that read pictures

What Ollama has of them, and how much there is to download, on 25 December 2026. Nobody has tried one of these
in Dardo.

| In Ollama | Download | What to know |
|---|---|---|
| [`qwen3-vl`](https://ollama.com/library/qwen3-vl/tags) as `2b-instruct`, `4b-instruct` or `8b-instruct` | 1.9, 3.3 or 6.2 GB | Its makers say that it [operates the screens](https://huggingface.co/Qwen/Qwen3-VL-4B-Instruct) of computers and phones. On Windows and Linux, if you have no plan and no key, Dardo takes `4b-instruct` by itself when it is there |
| [`qwen3.5`](https://ollama.com/library/qwen3.5/tags) as `0.8b`, `2b`, `4b` or `9b` | 1.2, 2.7, 3.3 or 6.6 GB | It thinks first, and Dardo turns that off |
| [`gemma4`](https://ollama.com/library/gemma4/tags) as `e2b` or `e4b` | From 4.6 or 6.6 GB | Its makers name [“screen and UI understanding”](https://gemma.ai/models/gemma-4/model-card/) |
| [`molmoweb2`](https://ollama.com/library/molmoweb2) as `2b` or `4b` | From 2.0 or 3.4 GB | Made to click and type in web pages. Dardo does not know how it points |

### Others that people ask about

- **GLM.** Not every one reads pictures. [GLM-4.6V-Flash](https://huggingface.co/zai-org/GLM-4.6V-Flash) does,
  with 9 billion parameters, and [GLM-5.3-Flash](https://huggingface.co/zai-org/GLM-5.3-Flash), with 320 billion.
  Dardo does not know how they point: try them with the line for the grid and without it. It does not know them
  in Ollama, either. If you have no other there, it says that no model sees pictures.
- **DeepSeek.** V4.1 Flash reads pictures, but it is [511 GB](https://ollama.com/library/deepseek-v4.1-flash)
  large. With a key it runs [at DeepSeek itself](https://api-docs.deepseek.com/guides/vision/):
  `deepseek:deepseek-flash`.
- **Holo 4** is [made for using a computer](https://huggingface.co/Hcompany/Holo4-27B). It has 27 billion
  parameters, and its license does not allow commercial use.

## Try one yourself

No command does this for you. These ten orders have a little of everything, and nothing is sent, paid or
deleted in them. Say or type each one twice, in your own language:

1. With a web page open: “What is this page about?”
2. “Which file in my Downloads folder is the largest?”
3. With the settings of an app open: “Where do I change the language here?”
4. “Make a folder called Trips on my desktop.”
5. “Open the calculator and work out 17 times 23.”
6. “Make a new note with milk, bread and eggs, each on a line of its own.”
7. With a folder open: “Show these files as a list, the newest first.”
8. With a page open that has a form: “Write Ada Example where the name goes. Don't send it.”
9. “Look up what is next in my calendar and write it in a new note.”
10. With a web page open: “Put the title of this page and its address in a new note.”

The first three are questions, four to eight are work in one app, and nine and ten go through two. Leave out
short orders such as “scroll down”: Dardo does those without the model. Stay there while it works. Esc twice
stops it.

Write down for each:

- **Right or wrong,** by what you see and not by what it says. Right is that the thing is done and nothing else
  has changed.
- If it is wrong, **what it did instead,** and whether it said that it was done. With a model on your own
  computer Dardo leaves out the last look, and says at the end that it could not check it.
- **How long** until it did something, and until it was done. On a Mac the history has the second one: click on
  anything in the panel. On Windows and Linux `--runs-dir FOLDER` writes down how long each answer took. Your
  words are in there, too, so keep that folder to yourself.

And once: the exact name of the model and its size, what runs it and with how much room, your computer and its
memory, the version of Dardo (`dardo doctor` begins with it) and your language.

Then [tell us](../README.md#write-to-me), best in an issue, without names, messages or pictures of your own. One
that did badly helps as much as one that did well: that is how the smallest one will be found.
