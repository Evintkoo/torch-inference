# Copyright (c) 2026 Torviello.
"""Export text-to-speech TorchScript assets for the engine's ``tts`` task.

    python3 -m torviello_engine.model_export tts-fixture --out models/engine-demo-tts
    python3 -m torviello_engine.model_export tts --out $WORK/models/speecht5-tts

The real model is Microsoft SpeechT5 (MIT) with the SpeechT5 HiFi-GAN vocoder
(MIT) and one CMU ARCTIC x-vector speaker embedding (MIT dataset). The whole
text-to-waveform pipeline, including the autoregressive decode loop, is one
scripted module: ``forward(token_ids[1, n] as float) -> waveform[1, samples]``
at 16 kHz. Needs ``torch``, ``transformers``, and network access once.
"""

from __future__ import annotations

import io
import urllib.request
import zipfile
from pathlib import Path

from torviello_engine.model_export import _speech_registry_entry, _trace_bytes, write_asset

TTS_FIXTURE_ID = "engine-demo-tts"
TTS_FIXTURE_LABELS = ["<pad>", "<s>", "</s>", "<unk>", "▁", "h", "e", "l", "o", "w", "r", "d"]
SAMPLES_PER_TOKEN = 400
SPEAKER_ZIP = (
    "https://huggingface.co/datasets/Matthijs/cmu-arctic-xvectors/resolve/main/spkrec-xvect.zip"
)
SPEAKER_FILE = "spkrec-xvect/cmu_us_slt_arctic-wav-arctic_b0258.npy"


def export_tts_fixture(out: Path) -> str:
    """Trace a module whose output length is proportional to the token count."""
    import math

    import torch

    class Tone(torch.nn.Module):
        def forward(self, ids: torch.Tensor) -> torch.Tensor:
            stretched = torch.ones_like(ids).repeat_interleave(SAMPLES_PER_TOKEN, dim=1)
            phase = stretched.cumsum(1) * (2 * math.pi * 440 / 16000)
            return torch.sin(phase) * 0.5 + ids.sum() * 0.0

    data = _trace_bytes(Tone(), torch.ones(1, 5))
    write_asset(out, TTS_FIXTURE_ID, data)
    return _speech_registry_entry(
        model_id=TTS_FIXTURE_ID,
        display_name="Engine demo synthesizer",
        task="tts",
        data=data,
        license_id="MIT",
        description="Tone fixture: 400 samples at 16 kHz per token id. Not a trained model.",
        labels=TTS_FIXTURE_LABELS,
        size=1,
    )


def _speaker_embedding():  # noqa: ANN202
    import numpy as np
    import torch

    with urllib.request.urlopen(SPEAKER_ZIP, timeout=120) as response:  # noqa: S310
        archive = zipfile.ZipFile(io.BytesIO(response.read()))
    return torch.tensor(np.load(io.BytesIO(archive.read(SPEAKER_FILE)))).reshape(1, -1).float()


def _traced_parts(model, vocoder, speaker, sample_ids):  # noqa: ANN001, ANN202
    import torch

    class Encoder(torch.nn.Module):
        def __init__(self) -> None:
            super().__init__()
            self.encoder = model.speecht5.encoder

        def forward(self, ids: torch.Tensor) -> torch.Tensor:
            return self.encoder(
                input_values=ids, attention_mask=torch.ones_like(ids), return_dict=True
            ).last_hidden_state

    class Step(torch.nn.Module):
        def __init__(self) -> None:
            super().__init__()
            self.prenet = model.speecht5.decoder.prenet
            self.decoder = model.speecht5.decoder.wrapped_decoder
            self.post = model.speech_decoder_postnet

        def forward(self, sequence: torch.Tensor, memory: torch.Tensor, voice: torch.Tensor):
            hidden = self.prenet(sequence, voice)
            last = self.decoder(
                hidden_states=hidden,
                attention_mask=None,
                encoder_hidden_states=memory,
                encoder_attention_mask=None,
                return_dict=True,
            ).last_hidden_state[:, -1]
            return self.post.feat_out(last).view(1, 2, 80), torch.sigmoid(self.post.prob_out(last))

    class Vocode(torch.nn.Module):
        def __init__(self) -> None:
            super().__init__()
            self.post = model.speech_decoder_postnet
            self.vocoder = vocoder

        def forward(self, spectrogram: torch.Tensor) -> torch.Tensor:
            return self.vocoder(self.post.postnet(spectrogram))

    with torch.no_grad():
        encoder = torch.jit.trace(Encoder().eval(), sample_ids, check_trace=False)
        memory = encoder(sample_ids)
        zeros = torch.zeros(1, 3, 80)
        step = torch.jit.trace(Step().eval(), (zeros, memory, speaker), check_trace=False)
        vocode = torch.jit.trace(Vocode().eval(), torch.randn(1, 40, 80), check_trace=False)
    return encoder, step, vocode


def _synthesizer(encoder, step, vocode, speaker):  # noqa: ANN001, ANN202
    import torch

    class Synthesizer(torch.jit.ScriptModule):
        def __init__(self) -> None:
            super().__init__()
            self.encoder = encoder
            self.step = step
            self.vocode = vocode
            self.register_buffer("voice", speaker)

        @torch.jit.script_method
        def forward(self, ids_float: torch.Tensor) -> torch.Tensor:
            memory = self.encoder(ids_float.to(torch.long))
            limit = int(memory.size(1) * 20 / 2)
            sequence = torch.zeros(1, 1, 80)
            frames = []
            for _ in range(limit):
                frame, stop = self.step(sequence, memory, self.voice)
                frames.append(frame)
                sequence = torch.cat([sequence, frame[:, -1:, :]], dim=1)
                if float(stop.sum()) >= 0.5:
                    break
            return self.vocode(torch.cat(frames, dim=1))

    return Synthesizer()


def export_tts(out: Path, model_id: str = "speecht5-tts") -> str:
    """Script SpeechT5 + HiFi-GAN with an in-module decode loop."""
    import torch
    from transformers import SpeechT5ForTextToSpeech, SpeechT5HifiGan, SpeechT5Processor

    processor = SpeechT5Processor.from_pretrained("microsoft/speecht5_tts")
    model = SpeechT5ForTextToSpeech.from_pretrained("microsoft/speecht5_tts").eval()
    vocoder = SpeechT5HifiGan.from_pretrained("microsoft/speecht5_hifigan").eval()
    speaker = _speaker_embedding()
    vocab = processor.tokenizer.get_vocab()
    labels = [""] * len(vocab)
    for piece, index in vocab.items():
        labels[index] = piece
    sample_ids = processor.tokenizer("hello world", return_tensors="pt")["input_ids"]
    parts = _traced_parts(model, vocoder, speaker, sample_ids)
    buffer = io.BytesIO()
    with torch.no_grad():
        torch.jit.save(_synthesizer(*parts, speaker), buffer)
    data = buffer.getvalue()
    write_asset(out, model_id, data)
    return _speech_registry_entry(
        model_id=model_id,
        display_name="SpeechT5 text to speech (English)",
        task="tts",
        data=data,
        license_id="MIT",
        description="microsoft/speecht5_tts with the SpeechT5 HiFi-GAN vocoder and one CMU ARCTIC "
        "speaker embedding, scripted with an in-module decode loop; exported locally, "
        "not redistributed by this repository.",
        labels=labels,
        size=1,
    )
