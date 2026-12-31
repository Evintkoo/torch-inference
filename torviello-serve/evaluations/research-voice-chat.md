# Research: stage 2 (voice) and stage 3 (chat)

Date 2026-12-30. No weights downloaded, nothing run. **V** = read at the source; **U** = unverified (memory, search summary, or inference).
`HF` = https://huggingface.co · `E` = torviello-engine · `S` = E/services/engine/src · `B:` = branch `product/multimodal-server`.

## 0. Conclusions

- **STT:** Whisper small (int8, 249 MB) and Whisper base (77 MB). The model offered first is the recommended one: small if it meets the stage 2 plan's speed and memory hypotheses on the reference computer, otherwise base; the plan's spike measures and decides, once. MIT/Apache, Indonesian and English.
- **TTS:** Supertonic 3 (398 MB, 31 languages incl. Indonesian, no phonemizer). Licence is BigScience Open RAIL-M (August 18, 2022): commercial use allowed, with restrictions we must pass on. **Owner decision.** Kokoro-82M (Apache) is the English fallback; it has no Indonesian.
- **Chat:** Qwen3-0.6B and Qwen3-1.7B, the `cpu-int4` ORT exports (525 MB, 1.41 GB). Apache-2.0.
- **Engine gap is bigger than a new route:** the runtime port takes one f32 tensor and returns one (`S/runtime/types.rs:57-93`, `S/runtime/onnx.rs:182-223`). Whisper, Kokoro, Supertonic and chat all need several named inputs, int64/bool tensors, several outputs, multi-file models and reused KV values.
- **No published ORT tokens/s for an M4 CPU was found.** The 10 tok/s bar must be measured.

## 1. What exists today

| Area | State | Evidence |
|---|---|---|
| STT | one-pass CTC only: `[1,samples]` in, `[1,frames,vocab]` out; WAV only; 120 s cap; `language` hint ignored | `S/api/stt/mod.rs:5-8,66`, `S/audio.rs:7,38` |
| TTS | char-level SpeechT5-style vocab in `labels`; 400 tokens; one voice; speed/pitch refused; output 24 kHz | `S/api/tts/text.rs:12-22`, `S/api/tts/mod.rs:85-120` |
| Resample / WAV | hand-written, no crate | `S/audio.rs:147,184` |
| Chat | `not_implemented` | `S/api/mod.rs:187,278` |
| ONNX | `ort =2.0.0-rc.15`, features std/download-binaries/tls-rustls (+coreml on macOS); no `half`, no `ndarray` | `E/services/engine/Cargo.toml` |
| CoreML | classifier only | `S/runtime/onnx.rs:105` |
| Model record | one file, one sha256; `labels`, `sample_rate`, `language` | `S/model.rs:25-45` |
| Defaults Serve must raise | body 1 MiB; timeout 30 s; **max model 1 GiB**; 2 loaded models | `S/config.rs:201-249` |
| Download hosts | huggingface.co, cdn-lfs.huggingface.co, *.hf.co, models.torviello.local | `S/config/envvars.rs:56-63` |

### Old branch: what to port, what not

| File | Useful | Do not copy |
|---|---|---|
| `B:src/core/whisper_onnx.rs` | log-mel (rustfft, 80 bins, 400/160), GPT-2 byte-level detokenizer | English hard-coded, greedy, 30 s truncation, non-merged decoder (re-runs full prefix each step), invented word timestamps |
| `B:src/core/kokoro_onnx.rs` | session pool, voice file = 510 x 256 f32 indexed by token count | ort rc.10 API |
| `B:src/core/g2p_misaki.rs` | phoneme-to-id table | tiny dictionary plus letter-by-letter fallback: bad speech |
| `B:services/llm/src/sampling.rs` | temperature/top-k/top-p and repetition penalty, pure, with tests | `rand 0.8` API; sorts the whole vocabulary each token |
| `B:services/llm` | `tokenizers` + ort layout | actix service, rc.10, `load-dynamic` |

The mel filterbank in the branch uses the HTK mel formula (`2595*log10`). Whisper's reference filters are Slaney-scale (**U**, from memory): check against `transformers` output before reuse.

## 2. Speech to text

Repos (**V**: HF API `?blobs=true`; it lists sha256 only for large files, the small files' sums were computed from the file at the pinned commit): `onnx-community/whisper-base` @ `27a07b4b52b3a4c5886134bb4320e93e1a4bbc7c`; `onnx-community/whisper-small` @ `36050c46d777d46dc4b5f43f6d90574fc38f8732`.
URL: `HF/<repo>/resolve/<commit>/<path>`.

| Model | File | Bytes | sha256 |
|---|---|---|---|
| base | onnx/encoder_model_quantized.onnx | 23,201,314 | `5862993336bf33acd23736071aae2b32261d3b1b2f37780194460d4ef974dd46` |
| base | onnx/decoder_model_merged_quantized.onnx | 53,693,315 | `fa3ef9902734ce5ae6f9ef2bdb2ba9a6c4b5785b09f4f420ce036573dc9d090b` |
| base | onnx/encoder_model.onnx (fp32) | 82,468,078 | `a9f3b752833b49e880dec91ee5b6d936112be7c3ea07c221024ba493439f46fe` |
| base | onnx/decoder_model_merged.onnx (fp32) | 208,521,528 | `514903744bb1b45803ec571af99b31110491c6f77b0a154825866995fb124b73` |
| small | onnx/encoder_model_quantized.onnx | 92,326,160 | `a43a83f3c5361cd591cfa7c36f14b43cf7cb22f47a415cc14a8d557be800fa92` |
| small | onnx/decoder_model_merged_quantized.onnx | 156,750,845 | `ec07c3cbb64172c39791e26ee870a65ac22b458c36722bfe2776b3dbf741e0c9` |
| small | onnx/encoder_model.onnx (fp32) | 352,825,870 | `b37cd6625dc36f9178ec7539a1876b9680ea26a910097e092be39dc766320c7b` |
| small | onnx/decoder_model_merged.onnx (fp32) | 615,324,301 | `6ed5e35feaba79ad2e89b368ddc7b4ddaa3c00b4c37a664375d3428a76fecc6a` |
| both | tokenizer.json | 2,480,466 | `27fc476bfe7f17299480be2273fc0608e4d5a99aba2ab5dec5374b4482d1a566` |
| both | preprocessor_config.json | 339 | `a6a76d28c93edb273669eb9e0b0636a2bddbb1272c3261e47b7ca6dfdbac1b8d` |
| base | config.json | 2,243 | `f4d0608f7d918166da7edb3e188de5ef1bfe70d9802e785d271fd88111e9cf4b` |
| small | config.json | 2,227 | `457854d452f17661e197d74aee12b8e74fb75ba30ebfaa7426d0d61ea1e08a18` |
| base | generation_config.json | 3,832 | `61070cf8de25b1e9256e8e102ded49d8d24a8369ed36ef84fdf21549e68125a0` |
| small | generation_config.json | 3,893 | `f538b28220c6a6d6f1af1458d4141cacb4ef4963df3de98a19490440c412ddf0` |

| Item | Value | Status |
|---|---|---|
| Encoder | `input_features` f32 `[1,80,3000]` → `last_hidden_state` `[1,1500,d]`; base d=512, small d=768 | names V in branch + optimum-onnx; shapes V from configs |
| Merged decoder in | `input_ids` i64 `[1,n]`, `encoder_hidden_states`, `past_key_values.{i}.decoder.key/value`, `past_key_values.{i}.encoder.key/value`, `use_cache_branch` bool `[1]` | V in github.com/huggingface/optimum-onnx (exporters/onnx/base.py, model_patcher.py); **U against these files** |
| Out | `logits`, `present.{i}.decoder.*`, `present.{i}.encoder.*` | same |
| KV shape | `[1,heads,past,64]`; base 6 layers/8 heads, small 12/12 | derived from config, U |
| KV cache | yes, merged: one file for first and later steps | V by file name; behaviour U |
| Prompt ids | sot 50258, en 50259, id 50275, transcribe 50359, translate 50358, notimestamps 50363, eot 50257 | V generation_config.json |
| Languages | 99, incl. id and en | V generation_config.json |
| Audio | 16 kHz, 80 mel, n_fft 400, hop 160, 30 s window | V preprocessor_config.json |
| Licence, maker | "code and model weights are released under the MIT License" https://github.com/openai/whisper#license ; HF cards openai/whisper-base and -small say apache-2.0 | V both; both permissive, record MIT and note it |
| Known weakness | hallucination and repetition, maybe worse in lower-resource languages | V github.com/openai/whisper/blob/main/model-card.md |
| Indonesian error rate per size | not looked up | U: measure |

Alternatives: `onnx-community/whisper-large-v3-turbo` (MIT; q4 encoder 425 MB + decoder 334 MB; 128 mel bins; different ids) is a later "best quality" entry, too big to be first (V sizes). `onnx-community/moonshine-base-ONNX` is English only, MIT (its model card).
Clips longer than 30 s need chunking (engine accepts 120 s). `_int8` and `_quantized` decoders are byte-identical; encoders differ (V hashes).

## 3. Text to speech

### 3.1 Supertonic 3 (recommended if the licence is accepted)

`Supertone/supertonic-3` @ `3cadd1ee6394adea1bd021217a0e650ede09a323` (V).

| File | Bytes | sha256 |
|---|---|---|
| onnx/duration_predictor.onnx | 3,700,147 | `c3eb91414d5ff8a7a239b7fe9e34e7e2bf8a8140d8375ffb14718b1c639325db` |
| onnx/text_encoder.onnx | 36,416,150 | `c7befd5ea8c3119769e8a6c1486c4edc6a3bc8365c67621c881bbb774b9902ff` |
| onnx/vector_estimator.onnx | 256,534,781 | `883ac868ea0275ef0e991524dc64f16b3c0376efd7c320af6b53f5b780d7c61c` |
| onnx/vocoder.onnx | 101,424,195 | `085de76dd8e8d5836d6ca66826601f615939218f90e519f70ee8a36ed2a4c4ba` |
| onnx/tts.json | 8,253 | `42078d3aef1cd43ab43021f3c54f47d2d75ceb4e75f627f118890128b06a0d09` |
| onnx/unicode_indexer.json | 277,676 | `9bf7346e43883a81f8645c81224f786d43c5b57f3641f6e7671a7d6c493cb24f` |
| voice_styles/F1.json (of F1-F5, M1-M5) | 292,046 | not verified yet |
| voice_styles/M1.json | 291,748 | not verified yet |
| LICENSE | 15,007 | `0d944a9110fed9a9602d60e0423a272903e7bd21ab060490774efc77c2275e9f` |

| Graph | Inputs (V: github.com/supertone-inc/supertonic/blob/main/rust/src/helper.rs) |
|---|---|
| duration_predictor | `text_ids` i64 `[b,len]`, `style_dp`, `text_mask` |
| text_encoder | `text_ids`, `style_ttl`, `text_mask` |
| vector_estimator (looped, the maker's example uses 8 steps and speed 1.05) | `noisy_latent`, `text_emb`, `style_ttl`, `latent_mask`, `text_mask`, `current_step`, `total_step` |
| vocoder | `latent` → waveform |

- Output names: `duration`, `text_emb`, `denoised_latent`, `wav_tts` (V the maker's rust/src/helper.rs); exact shapes: U (not read). Output is **44,100 Hz** (V tts.json); the contract fixes 24,000.
- Text front end: NFKD, a few replacements, wrap in `<id>…</id>`, map code points through `unicode_indexer.json`. **No phonemizer, no espeak** (V helper.rs).
- A Rust reference exists (MIT code, ort 2.0 rc, hound, rustfft, unicode-normalization, regex) (V).
- Languages include `id` and `en` (V model card). **Indonesian quality: U**, needs a native listener. The front end has no number/abbreviation expansion (code carries a TODO).
- Licence (V `HF/Supertone/supertonic-3/blob/main/LICENSE`): "BigScience Open RAIL-M" (August 18, 2022). §4a use restrictions must be an enforceable term in our licence to users; §4b ship the licence; §4c notices on modified files; §4d keep attribution; §5 all users must comply; §6 outputs are ours/users'. Attachment A has points a to m, among them l (no medical advice) and m (no justice, law-enforcement or immigration use); A(e) forbids publishing generated content without saying it is machine generated. §7 reserves a right to restrict use in violation and asks for reasonable efforts to use the latest version (bears on pinning a commit). It is not an open-source licence.
- Training data: not stated in the parts read (U).

### 3.2 Kokoro-82M (English fallback)

`onnx-community/Kokoro-82M-v1.0-ONNX` @ `1939ad2a8e416c0acfeecc08a694d14ef25f2231` (V).

| File | Bytes | sha256 |
|---|---|---|
| onnx/model_quantized.onnx | 92,361,116 | `fbae9257e1e05ffc727e951ef9b9c98418e6d79f1c9b6b13bd59f5c9028a1478` |
| onnx/model.onnx | 325,532,232 | `8fbea51ea711f2af382e88c833d9e288c6dc82ce5e98421ea61c058ce21a34cb` |
| voices/af.bin | 524,288 | `a4f11d9d055a12bfa0db2668a3e4f0ef8fd1f1ccca69494479718e44dbf9e41a` |
| voices/af_heart.bin | 522,240 | `d583ccff3cdca2f7fae535cb998ac07e9fcb90f09737b9a41fa2734ec44a8f0b` |
| voices/am_michael.bin | 522,240 | `1d1f21dd8da39c30705cd4c75d039d265e9bc4a2a93ed09bc9e1b1225eb95ba1` |
| tokenizer.json (phoneme ids) | 3,497 | `77a02c8e164413299b4b4c403b14f8e0e1c1b727db4d46a09d6327b861060a34` |

- In: `input_ids` i64 `[1,<=512]` (0 pad each end), `style` f32 `[1,256]` = voice[len(tokens)], `speed` f32 `[1]`. Out: waveform 24 kHz (V model card usage; output name U).
- Licence Apache-2.0 (V `HF/hexgrad/Kokoro-82M`), training data listed as permissive/non-copyrighted on the card.
- **No Indonesian.** Voices cover US/UK English, Japanese, Mandarin, Spanish, French, Hindi, Italian, Brazilian Portuguese (V VOICES.md). Feeding Indonesian through another language's phonemes would be a hack, not support.

### 3.3 Rejected for Indonesian

| Candidate | Why | Source |
|---|---|---|
| Piper `id_ID-news_tts-medium` | dataset CC BY-NC-SA 4.0 (non-commercial); repo tag "mit" does not cure it; needs espeak-ng | V MODEL_CARD in `HF/rhasspy/piper-voices` |
| `facebook/mms-tts-ind` | CC BY-NC 4.0 | V HF API |

### 3.4 Phonemes and the GPL (only needed for Kokoro or Piper)

- Kokoro's maker uses misaki, with espeak-ng as fallback and as the whole front end for several languages (V VOICES.md).
- espeak-ng is **GPL-3.0-or-later** (V https://github.com/espeak-ng/espeak-ng#license-information).
- Linking it, **statically or dynamically**, makes one combined work under the GPL (V https://www.gnu.org/licenses/gpl-faq.html#GPLStaticVsDynamic). Shipping such a binary means offering the complete corresponding source of the whole program under GPL-3. That conflicts with our own licence file.
- A separate espeak program over pipes is normally a separate work (same FAQ, #MereAggregation), but we would still distribute espeak with its licence and source, and the boundary is a legal judgement (U). Get legal advice before this route.

| Permissive way | Cost |
|---|---|
| Model without phonemes (Supertonic) | OpenRAIL-M terms |
| `misaki-rs` 0.12.0, MIT, `default-features=false` | English only; unknown words become a marker (no fallback). The `silver` dictionary was generated with espeak-ng (github.com/hexgrad/misaki issue 51); `default-features=false` leaves it out |
| User installs espeak-ng themselves; we call it if present | breaks G1 (one file) |
| `voice-g2p` 0.2.2, MIT | same dictionary question (U); espeak optional (U, search summary) |

Trap: `espeak-rs`, `espeak-rs-sys`, `piper-rs` say MIT on crates.io but build GPL espeak-ng (licence V; bundling U). `misaki-rs` enables `espeak` **by default** (V README). `OHF-Voice/piper1-gpl` embeds espeak-ng and is GPL (V README).

## 4. Chat

| Model | Repo @ commit | ONNX file | Bytes | sha256 | Verdict |
|---|---|---|---|---|---|
| Qwen3-0.6B | onnx-community/Qwen3-0.6B-ONNX @ `79346d370dfae34801d26993fda9ae2372900fd0` | onnxruntime/cpu_and_mobile/cpu-int4-kld-block-128/model.onnx | 524,589,133 | `35fe34321ea9b1eaa43dfa648dd199903d01d93f97dc2b24fe1d16079ebea957` | first model, spike |
| Qwen3-1.7B | onnx-community/Qwen3-1.7B-ONNX @ `3231b522c6e703b2f9b3cd8ea27426a1289a02f2` | same path | 1,408,943,689 | `9fddc5a0a7f9c51132c376db8fe44774b17a8e42d721c4d289ade16af87da0bd` | the 1-2B bar |
| Qwen3.5-0.8B | onnx-community/Qwen3.5-0.8B-ONNX @ `8fe9dbe3fb39fe902e18df9be84b6a0ac77ae0f6` | decoder_model_merged_q4 (.onnx+data) + embed_tokens_q4 | 876,359+485,425,152 + 857+162,897,920 | data `fb382006…`, `9210b1d2…` | later: hybrid cache (recurrent + conv), vision model, two sessions |

Also needed per Qwen3 folder: `onnxruntime/cpu_and_mobile/cpu-int4-kld-block-128/tokenizer.json` 11,422,648 B `979d160e081df25a1bf7f4e2e8f4c441b5dfdc9a8e84aec9f32e80445e1b59b8` (both repos; the root `tokenizer.json` is another file, 9,117,040 B, `e7a95fce…`); `onnxruntime/cpu_and_mobile/cpu-int4-kld-block-128/genai_config.json` 1,520 B (0.6B `67348085a5b994a6b6d94e56e395e675d8ef4732c3c46ff75de30a541489fd3f`; 1.7B `d328d2ad4cbd7915eee3ad047eabfc562d8daf7307b202c1e6aaef4e8a236ba2`); `chat_template.jinja` (root) 4,116 B `87a2728cb8dc9fe424d624542f6060ec05a1d285ebbec578bb078900e33396b5`. All V; small files' sums computed from the file at the pinned commit.

| Item | Value | Status |
|---|---|---|
| Inputs | `input_ids`, `attention_mask`, `past_key_values.%d.key`, `past_key_values.%d.value` | V genai_config.json |
| Outputs | `logits`, `present.%d.key`, `present.%d.value` | V genai_config.json |
| position_ids | not listed, so not an input | U until the graph is opened |
| KV shape | `[1, 8, past, 128]`, 28 layers, both sizes | V config; axis order U |
| Vocab / stop | 151,936 / 151645, 151643 | V genai_config.json |
| Defaults | temperature 0.6, top_k 20, top_p 0.95 | V 0.6B genai_config.json |
| Ops | ORT builder emits GroupQueryAttention, MatMulNBits, SimplifiedLayerNormalization, maybe RotaryEmbedding, GatherBlockQuantized | V builder source (microsoft/onnxruntime-genai, builders/base.py); **which ones are in these files: U** |
| Stock ORT CPU | GroupQueryAttention, MatMulNBits, SimplifiedLayerNormalization, GatherBlockQuantized are `com.microsoft` contrib ops listed under CPUExecutionProvider | V onnxruntime docs/OperatorKernels.md |
| ORT version behind rc.15 | 1.31.0 badge | V README at tag v2.0.0-rc.15; prebuilt includes contrib ops: U |
| onnxruntime-genai needed? | no; it is a helper library. We write the loop | U until loaded in plain ORT |
| CoreML | dynamic KV shapes and contrib ops: plan CPU only | U |
| Licence | Apache-2.0 | V `HF/Qwen/Qwen3-0.6B`, `HF/Qwen/Qwen3-1.7B` cards; the ONNX repos declare no licence field, cite base |
| Indonesian | maker claims "100+ languages"; Qwen3.5 "201" | claim V; **Indonesian quality U**, expect weak at 0.6B |

Chat template (V chat_template.jinja): ChatML `<|im_start|>role\ncontent<|im_end|>\n`; generation prompt `<|im_start|>assistant\n`, plus `<think>\n\n</think>\n\n` when `enable_thinking=false` (set it). It uses `namespace`, `[::-1]`, `tojson`, and Python string methods `startswith/endswith/split/strip/lstrip/rstrip`, so minijinja needs `minijinja-contrib` `pycompat` and the `json` feature (rendering U).

Other candidates: Granite 4.0 350M/1B (Apache-2.0; `-ONNX-web` repos; hybrid config type; language list has no Indonesian, V card). SmolLM2 (Apache; English-first, U). LFM2-1.2B (`lfm1.0` custom licence; no Indonesian in list, V). Gemma 3 1B (Gemma terms, gated at Google, V; fails "licence read, commercial" without owner/legal review). Older Qwen2.5-0.5B/1.5B (Apache) have only transformers.js exports.

### Speed

No ONNX Runtime number for Qwen on an M4 CPU was found (two searches). Nearby, **U, a third party's figure, not comparable**: Qwen2.5-1.5B q4 on base M4 16 GB 71.3 tok/s under Ollama (https://modelfit.io/bench/). It does not tell us what ORT on CPU does.

## 5. Rust crates (crates.io API, V licence/version; build nature partly U)

| Crate | Version | Licence | Build | Use |
|---|---|---|---|---|
| tokenizers | 1.0.1 (Dec 24, six days old) | Apache-2.0 | Rust only per dep list (tk-encode/tk-serialize, no onig, no esaxx); `regex` = fancy-regex. Default-feature set differs from 0.2x | chat, Whisper decode. 0.2x line pulls C++ `esaxx-rs` |
| minijinja / minijinja-contrib | 3.1.0 | Apache-2.0 | pure Rust (U) | chat template; `pycompat` |
| rustfft / realfft | 6.4.1 / 3.5.1 | MIT/Apache; MIT | pure Rust (U) | log-mel, hand-written as in branch |
| mel_spec | 0.6.0 | MIT | native parts U | not needed |
| rubato | 5.2.0 | MIT/Apache | pure Rust (U), MSRV 1.87 | better resampling than the current `S/audio.rs:147` |
| symphonia | 0.6.1 | **MPL-2.0** | pure Rust (U) | only if mp3/ogg/m4a. Browser can convert to 16 kHz WAV instead (no crate) |
| hound | 3.5.1 | Apache-2.0 | pure Rust | not needed, engine has WAV code |
| unicode-normalization | 0.1.26 | MIT/Apache + Unicode-3.0 | pure Rust | Supertonic NFKD |
| misaki-rs | 0.12.0 | MIT | pure Rust only with `espeak` off | Kokoro path only |
| ort | 2.0.0-rc.15 | MIT/Apache | prebuilt native ORT, MSRV 1.92 | in use |

Project licence allow-list (cargo-deny) not checked; MPL-2.0 and Unicode-3.0 may need adding.

## 6. What the contract already promises (`E/contracts/openapi.yaml`)

| Route | Promised | Fit / gap |
|---|---|---|
| `/stt` (l.463), alias `/api/v1/stt` | multipart `file`, `model_id`, optional `language`, `response_format` json\|text; protobuf twin; WAV only (415 otherwise), ≤120 s; `Transcript{text,language,duration_ms,segments?}` | Whisper fits. Must honour `language` (and define auto-detect); description says "CTC … greedy" and "segments are omitted": update text; non-WAV stays 415 |
| `/tts` (l.394), `/tts/stream` (l.434) | JSON/protobuf `text` (≤5000), `model_id`, `voice`, `speed` 0.5-2, `pitch`, `format` pcm_s16le\|wav, `sample_rate` 24000 only; 24 kHz mono; stream chunks ≤9600 B; 413 over 400 model tokens | Voices and speed are already in the schema, only refused today: additive. Pitch stays refused. Supertonic needs 44.1→24 kHz resample. `language` is in the JSON schema but not in the engine struct nor `SynthesizeRequest` (`inference.proto:129-138`): add it. Token limit text is model-specific: chunk long text instead |
| `/v1/chat/completions` (l.615) | **"Proxy … to the configured upstream"**; `ChatRequest{model?, messages[role system\|user\|assistant, content≤100000], stream, temperature 0-2, max_tokens 1-32768}`; SSE or JSON; 400/401/500/501/502/503/504 | Rewrite for local generation (ENG-012, AC-ENG-18 are about forwarding). Missing: 404, 409 task mismatch, 413 (context too long), 429; `top_p`, `stop`, `usage` |
| Stream event | `ChatStreamEvent{id, delta: string, finish_reason}` | **Not OpenAI's shape** (`choices[].delta.content`): OpenAI SDKs will not read it. No code emits it, so decide now |
| Response | `ChatResponse{id, created?, model?, choices[{index,message,finish_reason}]}` | close to OpenAI; add `object`, `usage` |

Schemas: `E/contracts/schemas/{speech,assistant}/`. Also: `/ws/audio` uses the STT path (`S/api/ws/mod.rs:321`), so it changes with it.

## 7. Top risks and cheap experiments

### Stage 2 (voice)

| # | Risk | Experiment |
|---|---|---|
| V1 | Indonesian is not good enough (Whisper base/small, Supertonic) | Python + onnxruntime: transcribe 20 Common Voice/FLEURS id clips with base, small (int8 and fp32), report WER and real-time factor; synthesize 20 sentences with numbers and abbreviations, a native speaker scores them blind. Half a day |
| V2 | OpenRAIL-M fails the catalog rule; then there is no permissive Indonesian TTS found | Put §4, §5, §7, Attachment A to the owner (and a lawyer) before any code. One page, yes/no |
| V3 | Port and files: one-tensor runtime, quantized ops (ConvInteger) on the three platforms, mel mismatch | Rust test with rc.15: load all six ONNX files, list inputs/outputs, run one known clip, compare mel and tokens with `transformers`; run in CI on the three OSes. 1 day |

### Stage 3 (chat)

| # | Risk | Experiment |
|---|---|---|
| C1 | Below 10 tok/s on M4 CPU for 1.7B, or 8 GB machines swap | Plain `ort` rc.15 loop, greedy, 1.7B int4: prefill time at 500 tokens, decode tok/s over 200 tokens, peak RSS; thread counts 4/6/8; load < 20 first. 1 day; runnable during stage 1 |
| C2 | Export does not work in stock ORT, or KV reuse copies every step | Same harness with 0.6B first: does it load, do 32 greedy tokens equal `transformers`; compare naive output-to-input against IoBinding |
| C3 | Answers in Indonesian are poor; template renders differently in minijinja | 30 Indonesian + 10 English prompts through both sizes, blind rating; render 6 conversations with minijinja and `apply_chat_template`, require byte equality |

Cross-cutting: catalog entries and `ModelRecord` are one file; voice and chat models are 3-15 files. Decide the multi-file manifest (per-file URL, size, sha256) before stage 2, preferably already in the stage 1 catalog format.

## 8. Not checked

- No graph was opened: input/output names of the actual files, op lists and opsets are from configs and exporter code.
- Nothing run: no speed, memory, quality, Windows/Linux loading.
- Indonesian quality of every model. Common Voice/FLEURS licences for test clips.
- Supertonic output names, training data, sections of the licence beyond §4-7.
- The method behind the speed figure in §4; transitive build scripts of the crates; cargo-deny policy.
- Silero-type voice detection and microphone capture in the page.
