# Torviello Serve: design of the local web app

Status: approved by the owner on 2026-12-30; the layout of the screens was revised the same day. Stage 1 is built and ships
from version 1.4.0 ([proof log](../evaluations/2026-12-30-stage-1-plan.md#proof-log)); stages 2 and 3 are planned, not built. Plan for stage 1: [stage 1 plan](../evaluations/2026-12-30-stage-1-plan.md).

"Owner" marks what the owner decided on 2026-12-30. "Proposed" marks our calls, open to correction.

## Intent

- **Owner:** the next release cannot be only the engine. It must include Serve, with a web page, so people can try it locally.
- **Owner:** Serve is everything: image, voice and chat, with a model catalog, model management and observability, in one full web app.
- **Owner:** chat runs on our own engine, not on another inference program.

Why it is needed, checked on 1.3.0 on 2026-12-30: a new user opens `/ui`, but `/models` answers 401 until they make a token
themselves. None of the 8 catalog entries is an ONNX model, the only real model format the download reads, and every download address is a
placeholder (`models.torviello.local`). A new user cannot try anything.

## Goals

- G1 A new user downloads one file, starts it, and gets a first real result in the browser without a token, a terminal
  command beyond the start, or a file from elsewhere. Proposed limit: 5 minutes on a 50 Mbit/s line.
- G2 The user can find, download, load, unload and delete models, and add their own ONNX model.
- G3 The user can try images, voice and chat on those models, and copy the matching API call.
- G4 The user can see what the engine is doing: requests, speed, errors, memory, loaded models and logs.
- G5 After the models are downloaded, everything works with the network off (PA-002).

## Non-goals

Accounts, several users, access from other machines, training, image generation, agents and tools, a hosted service, a
desktop window (the browser is the window), GPU support beyond what the engine has. Remote deployment stays as described in
`cloud-deployment.md`.

## Anti-goals: it fails even if it works when

- the page shows a model or a button that cannot run on this computer;
- an unverified model, or one whose licence we did not read, is in the catalog;
- the engine becomes larger or slower for people who only want the engine;
- a website the user visits can use the local server.

## Approaches considered

| Approach | Gives | Costs | Verdict |
|---|---|---|---|
| A. Add everything to the engine's `/ui` | one program | the engine carries the app, downloads and history | rejected: breaks the third anti-goal |
| B. Serve is its own program and starts the engine | a small engine, an app that can grow | two programs to maintain and ship together | **chosen**: it fits the owner's description of a full web app |
| C. Revive the old multimodal server | chat, voice and image screens exist | a second inference engine, not the one we measure; old React design | rejected; its Whisper, Kokoro, detection and token-sampling code may be ported |

For chat, llama.cpp was considered and dropped by the owner's decision to use our own engine.

## How it fits together

```
browser ── http://127.0.0.1:<port> ──> torviello-serve ──> torviello-engine (child process, private port, random secret)
                                        ├ web app (Svelte, built with torviello-design, embedded)
                                        ├ catalog and user models
                                        └ metrics history and logs
```

- **torviello-serve** (new, Rust, in `torviello-serve/`): serves the web app, starts and stops the engine, restarts it once
  if it dies and then says so, forwards API calls to it, keeps history, opens the browser.
- **torviello-engine**: does all inference and all model downloads, as today. Serve never runs a model.
- **Download:** one archive per platform (macOS Apple silicon, Linux x86_64, Windows x86_64) holding both programs. The
  engine-only download stays.
- **Data** lives in the user's own application-data folder, never beside the program, so an update keeps the models.

Proposed: Rust, because the engine, its packaging and its release workflow already use it; Svelte, because the design
components are Svelte.

## The screens

The rules for the page, with their sources, are in [ui-guidelines.md](ui-guidelines.md).

**Owner, 2026-12-30:** the page must look and work like a modern web app, not like a document. The owner saw a clickable
mockup of the layout below and told us to go on with it.

```
┌ torviello Serve ┬ D-FINE small ▾   Finds objects in a photo   [Search ⌘K] [Add photo] ┐
│ Playground      │                                        │ 4 objects found     365 ms  │
│ Models          │                                        │ person  ▬▬▬▬▬▬▬▬▬▬▬▬▬  95%  │
│ Activity        │        the photo, as large as          │ laptop  ▬▬▬▬▬▬▬▬▬▬▬▬   90%  │
│ Logs            │        the window allows, with         ├─────────────────────────────┤
│ API             │        the boxes on it                 │ Hide weak results   below 50%│
│ Settings        │                                        ├─────────────────────────────┤
│                 │                                        │ curl  Python  JavaScript    │
│ Engine running  ├────────────────────────────────────────┴─────────────────────────────┤
│ memory, device  │ Requests ▂▂▇▂▇▂▂▂▇▇▂▂▂▇▂▂▂   taller is slower, orange is this page     │
└─────────────────┴──────────────────────────────────────────────────────────────────────┘
```

- The window is one frame that does not scroll as a whole: screens on the left with the engine's state under them, the work
  in the middle, the details of what is selected on the right. On a phone the screens are a bar at the bottom and the
  details follow the work.
- The request strip is on every screen: one bar per request the engine answered, its height the time it took. A click on a
  request made from this page brings its photo and answer back.
- Pointing at a result lights up its box in the photo, and the other way round.
- ⌘K or Ctrl+K opens a search over screens, models and actions. Everything in it can also be reached without it.
- The Models screen shows the memory loaded models use, and what the selected model would add.

| Screen | What it does |
|---|---|
| First start | offers one small image model, shows its size and licence, downloads it on a click, then opens the Playground |
| Playground | one tab per task. With no model for a task it offers the catalog's recommended one instead of an empty form |
| Models | the catalog and the user's own models: size, licence, languages, memory needed, state, and download, load, unload, delete, add |
| Activity | requests per second, latency (middle and slowest 1%), errors, memory, queue, per model; last hour live |
| Logs | the engine's structured log, filter by level and model, follow, copy. Never request content |
| API | the address, ready-to-copy calls for curl, Python and JavaScript, and the engine's API reference |
| Settings | model folder, port, Neural Engine on or off, sessions and threads, limits. Shows which change needs a restart |

Every screen works at 390 px and by keyboard. New reusable parts (tables, meters, inputs, message list) go into
`torviello-design` first (GOV-12.09).

## Installing it

- Proposed: signed installers, so a double click works: a notarised macOS app and a signed Windows installer; Linux keeps an
  archive. This needs an Apple Developer account and a Windows certificate in the owner's name.
- The build does not wait for them. Until they exist, a development build installs with one copied command, and the site says
  so. The release is held to G1's "no terminal" promise only on platforms that are signed.

## The model catalog

- A file in the repository, reviewed like code and shipped in the download. No server of ours is contacted.
- Each entry: id, name, task, plain description, file address pinned to a revision, size, sha256, licence and its link,
  languages, memory needed (measured), platforms it was run on, input settings and labels.
- An entry is accepted only after: the licence was read at its source and allows commercial use; the file loads in the
  packaged engine; a known input gives the expected answer; speed and memory were measured on one named computer.
- Proposed size: 2 image classifiers and 1 detector at stage 1; 1 or 2 per voice direction at stage 2; 2 chat models at
  stage 3. Which ones is decided by those checks, not here.
- Proposed: files are used exactly as published (converted copies on Hugging Face), so we host no models. The engine learns to prepare their
  input and read their output instead (see the table below).
- Proposed: "licence allows commercial use" means the licence of the model file. If the training data has its own terms,
  the entry says so in plain words.
- "Add your own": the user picks an ONNX file and answers what the engine needs (task, input size, image preparation, labels). A failed load
  says why. The file is copied into the model folder.

## Security

- Listens on 127.0.0.1 only; there is no setting to change that in this version.
- No token for the browser, so every request must carry the right `Host`, and any request that changes something or runs a
  model must come from our own page (`Origin`) or carry no `Origin` (a local program). This stops hostile websites, including
  DNS rebinding.
- The engine gets a new random secret at each start. Serve also overrides the engine's list of public routes, so only its
  health check answers without the secret.
- Limit, stated on the API page: any program or user on the same computer can use Serve.
- Downloads keep the engine's rules: allowlisted hosts, https, sha256 checked before use.
- Text from models, logs and file names is shown as text, never as HTML. Prompts, audio and images are never logged or kept
  on disk; chat history lives in the page and is gone when it closes.

## What the engine must gain

| Need | Today | Stage |
|---|---|---|
| Add and delete a model while running (`POST` and `DELETE /api/v1/models`) | answers "not implemented" | 1 |
| Prepare images the way each model was trained (normalise by mean and deviation, crop), set per model | stretches the image to size, values from 0 to 1 only | 1 |
| Read the output of at least one detector family whose licence allows commercial use | one fixed row layout | 1 |
| Cancel a download; resume is not required | not possible | 1 |
| Larger uploads for photos and audio | 1 MiB by default; Serve sets a higher limit, no engine change | 1 |
| More than 2 loaded models | a setting; Serve sets it from the computer's memory | 1 |
| Speech to text with Whisper (audio features, repeated decoding) | one-pass models only | 2 |
| Natural speech with more than one voice (text to phonemes, voice choice) | one voice, token ids in | 2 |
| Text generation: tokenizer, chat template, memory of earlier tokens, sampling, streaming, stop | `/v1/chat/completions` answers "not implemented" | 3 |

Chat changes requirement ENG-012, which today allows only forwarding to another server. That text is updated in the same
change as the feature, citing the owner's decision.

## Order of work

This is several projects. Each stage gets its own plan, tests and release, and each leaves something people can use.

1. **The app and images** (proposed as the next release): Serve, the package, all screens, catalog, observability, image tasks. The Voice and Chat tabs
   are not shown until they work.
2. **Voice:** speech to text and text to speech.
3. **Chat:** text generation in the engine.

Before stage 3 is planned, a throwaway test decides whether our engine can generate text fast enough on ONNX Runtime.
Proposed bar: at least 10 tokens per second on an Apple M4 with a chat model of 1 to 2 billion parameters. Below that we
bring the numbers back to the owner. The test can run during stage 1.

## How we know it works

- A person who has never seen it reaches a first result alone on a Mac, within G1's limit. Linux and Windows run the
  automated path in CI; until a person has tried them, the site says so.
- An automated browser test runs the whole path on the real package: first start, download, load, classify, unload, delete.
- With the network off after the download, the same path passes.
- Killing the engine shows the problem and recovers once; killing Serve leaves no engine running.
- Requests with a foreign `Host` or `Origin` are refused.
- The engine-only download does not grow or slow down in stage 1 beyond the measured noise.
- Repeated image requests through Serve keep at least 90% of the throughput of calling the engine directly on ResNet-class models.

## Landing page

When stage 1 is released, the site's main action becomes "Try it on your computer" with the Serve download, a real screenshot
and the three steps. Voice and chat are not promised before they work.

## Left to the builder

Module layout, exact component list, how metrics are sampled, port choice when the default is taken, test fixtures.
