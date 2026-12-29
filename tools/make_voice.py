"""Records everything the ship's computer says, in both of its voices, with the open speech model Kokoro.

    PYTHON_WITH_KOKORO tools/make_voice.py MODEL_FOLDER [twins|many] [name of a line ...]

The Twins are two girls who say everything together, one in each ear, calm and a little too much alike. The Many are one
woman with many others in her: four voices that start and end every sentence together, and one more under them that has no
melody left. Both come from Diastole, another game by the same author.

The model folder holds config.json, kokoro-v1_0.pth and, in voices/, af_heart.pt and bf_emma.pt from
https://huggingface.co/hexgrad/Kokoro-82M (Apache 2.0). Python 3.12 needs the packages kokoro and soundfile, and spaCy its
en_core_web_sm. ffmpeg has to be installed as well. None of that belongs to the game, only the recordings in
assets/audio/voice do. A test in src/sound.rs says if one is missing.
"""

import re
import subprocess
import sys
import tempfile
from pathlib import Path

import numpy as np
import soundfile
import torch

# Newer versions of PyTorch dropped this. A package that is not used here still asks for it.
if not hasattr(torch.jit, "script"):
    torch.jit.script = lambda function=None, *args, **kwargs: function

from kokoro import KModel, KPipeline

OUT = Path(__file__).resolve().parent.parent / "assets" / "audio" / "voice"
MODEL_RATE, RATE = 24_000, 44_100
# How loud a finished line is, in LUFS, so that neither voice drowns the other, and the highest peak it may have.
LOUD, PEAK = -14.0, 0.95

# What The Twins say, and what The Many say. The Twins say "you" and never "we". The Many say "we", except where a pilot in
# trouble has to understand at once.
LINES = {
    "lances_hot": ("Lances too hot.", "Lances too hot."),
    "lances_ready": ("Lances ready.", "Lances ready."),
    "shield_down": ("Shield down.", "Shield down."),
    "shield_back": ("Shield is back.", "Shield is back. We are covered."),
    "hull_failing": ("Hull failing.", "Hull failing."),
    "fuel_low": ("Low on fuel. Every station sells some.", "Low on fuel. We are thirsty."),
    "too_fast": ("Too fast.", "Too fast."),
    "raider": ("A raider is closing in.", "A raider is closing in. It is alone. We never are."),
    "raiders": ("Raiders closing in. More than one.", "Raiders closing in. There are more of us."),
    "hunter": ("A headhunter has found you.", "A headhunter has found us. Only one of us is wanted."),
    "clear": ("All clear. Nicely done.", "All clear. We are all still here."),
    "patrol": ("A patrol wants to see your hold. Stop the ship.", "A patrol wants to see inside us. Stop the ship."),
    "aboard": ("Wardens aboard. Hold still.", "Wardens aboard. Hold still. We feel their boots."),
    "clean": ("Nothing found. Off you go.", "They found nothing. They did not ask us."),
    "price": ("There is a price on you now.", "There is a price on us now. We remember why."),
    "launch": ("Clamps open. Safe flight.", "Clamps open. We are loose."),
    "lane": ("You are in the lane. Nice and slow.", "We are in the lane. Slowly now."),
    "pilot": ("The berthing pilot has the stick. Sit back.", "The berthing pilot has the stick. We allow it."),
    "berthed": ("Berthed. Mind the step.", "Berthed. Something holds us."),
    "charge": ("Charging the jump. Hold on.", "Charging the jump. We hold our breath."),
    "arrive": ("Here you are.", "We have arrived."),
    "wreck": ("There is a wreck on the way in. Have a look.", "A wreck on the way in. Nobody in it answers us."),
    "full": ("The hold is full.", "The hold is full. We can swallow no more."),
    "find": ("That one is new. It goes in the log.", "This is new to us. It goes in the log."),
    "contact": ("Something is out there. It does not answer.", "Something is out there. It will not speak to us."),
    "hello": ("Hello. This is how your ship sounds now.", "We are your ship. There are more of us than you think."),
}

# The Twins stand close, in a small hard room.
CLOSE = f"aresample={RATE},highpass=f=120,equalizer=f=3000:t=o:w=1.2:g=2.5,apad=pad_dur=0.25,acompressor=threshold=-24dB:ratio=3:attack=5:release=140:makeup=2.2,aecho=0.9:0.5:37:0.14,volume=10.5dB,alimiter=limit=0.9:level=false"
# How much of each is Emma (the rest is Heart), how small she is, how high she speaks, and how many seconds late. The first one leads.
TWINS = [(1.0, 1.20, 1.20, 0.0), (0.35, 1.15, 1.05, 0.030)]
# How much of the rise and fall is left in their voices, and how much of each girl reaches the other ear.
CALM, ACROSS = 0.45, 0.22
# How fast a sentence starts and ends at least. Stretched silence turns into a vowel ("uh, clamps open, uh"), and a start much
# faster than this swallows the first sound.
START, END = 1.15, 1.0
# The Many fill a big room of plate, and nothing is taken away below.
HALL = f"aresample={RATE},highpass=f=70,lowpass=f=9000,equalizer=f=2600:t=o:w=1.2:g=4,apad=pad_dur=0.6,aecho=0.9:0.75:43|71|113:0.26|0.20|0.13,acompressor=threshold=-24dB:ratio=4:attack=4:release=110:makeup=2.6,volume=6.5dB,alimiter=limit=0.9:level=false"
# How much of each is Heart (the rest is Emma), semitones down, loudness, place from left to right, and how many seconds late.
# The first one leads. More than three semitones down, and a woman turns into a man.
CROWD = [(0.35, 1.0, 1.00, 0.0, 0.0), (1.0, 0.0, 0.50, -0.8, 0.012), (0.0, 2.2, 0.55, 0.8, 0.018), (0.65, 3.0, 0.50, 0.0, 0.007)]


# --- building blocks --------------------------------------------------------------

def sentences(text):
    """Kokoro rushes through short sentences, so each one is spoken by itself."""
    return re.split(r"(?<=[.?]) ", text)


def trimmed(x):
    """Without the silence around it."""
    loud = np.flatnonzero(np.abs(x) > 0.012)
    margin = MODEL_RATE // 40
    return x[max(0, loud[0] - margin):loud[-1] + 2 * margin]


def paced(speed):
    """The speed of every sound in a sentence. The silence before it, the last sound and the silence after it are never slow."""
    def each(sounds):
        pace = torch.full((1, sounds + 2), float(speed))
        pace[0, 0], pace[0, -3:] = max(speed, START), max(speed, END)
        return pace
    return each


def lasting(x, samples):
    return np.interp(np.linspace(0, len(x) - 1, samples), np.arange(len(x)), x)


def lowered(x, semitones):
    """Played slower: lower, and as if from a larger body."""
    return np.interp(np.arange(0, len(x) - 1, 2 ** (-semitones / 12)), np.arange(len(x)), x)


def even(x):
    return x / np.sqrt((x ** 2).mean())


def flat(x, pitch):
    """The same words with every breath and melody taken out: the phase of each short piece is thrown away."""
    n, hop = 1024, int(MODEL_RATE / pitch)
    window = np.hanning(n)
    x = np.pad(x, n)
    out = np.zeros(len(x) + n)
    for i in range(0, len(x) - n, hop):
        out[i:i + n] += np.fft.fftshift(np.fft.irfft(np.abs(np.fft.rfft(x[i:i + n] * window)))) * window
    out = out[n:len(x) - n]
    return out * np.abs(x).max() / max(1e-9, np.abs(out).max())


def ready(x):
    """At the loudness the filters are made for."""
    level = np.sqrt((x[np.abs(x) > 0.05 * np.abs(x).max()] ** 2).mean())
    return x * min(0.125 / level, 0.92 / np.abs(x).max())


class Melody:
    """Sits between the model and its sound and changes the melody: `tune` moves it, `life` is how much of it is left."""

    def __init__(self, decoder):
        self.tune = self.life = 1.0
        self.sound, decoder.forward = decoder.forward, self.bend

    def bend(self, words, pitch, loudness, style):
        sung = pitch > 40
        if (self.tune, self.life) != (1.0, 1.0) and sung.any():
            middle = pitch[sung].median()
            pitch = torch.where(sung, (middle + (pitch - middle) * self.life) * self.tune, pitch)
        return self.sound(words, pitch, loudness, style)


# --- the two voices ---------------------------------------------------------------

def twins(say, melody, text):
    """Both girls say a sentence, and the second one takes as long as the first."""
    pause, pieces = np.zeros((int(MODEL_RATE * 0.24), 2)), []
    for sentence in sentences(text):
        out = None
        for ear, (emma, small, tune, late) in enumerate(TWINS):
            melody.tune, melody.life = tune, CALM
            clip = lowered(trimmed(say(sentence, 1 - emma, 0.86 / small)), -12 * np.log2(small))
            if out is None:
                long = len(clip)
                out = np.zeros((long + MODEL_RATE // 20, 2))
            clip = even(lasting(clip, long))
            late = int(late * MODEL_RATE)
            out[late:late + long, ear] += clip
            out[late:late + long, 1 - ear] += clip * ACROSS
        pieces += [pause] * bool(pieces) + [out]
    melody.tune = melody.life = 1.0
    return ready(np.concatenate(pieces))


def many(say, melody, text):
    """All of them say a sentence at the speed that makes them end together."""
    pause, pieces = np.zeros((int(MODEL_RATE * 0.26), 2)), []
    for sentence in sentences(text):
        long, crowd = None, []
        for heart, down, loud, side, late in CROWD:
            length = len(trimmed(say(sentence, heart, 0.95))) * 2 ** (down / 12)
            if long is None:
                long = length * 0.98
            clip = lowered(trimmed(say(sentence, heart, 0.95 * length / long)), down)
            crowd.append((even(lasting(clip, int(long))), loud, side, int(late * MODEL_RATE)))
        out = np.zeros((int(long) + MODEL_RATE // 8, 2))
        crowd.append((flat(crowd[0][0], 185.0), 0.50, 0.0, 0))
        for clip, loud, side, late in crowd:
            for ear, gain in enumerate((np.sqrt((1 - side) / 2), np.sqrt((1 + side) / 2))):
                out[late:late + len(clip), ear] += clip * loud * gain
        pieces += [pause] * bool(pieces) + [out]
    x = np.concatenate(pieces)
    t = np.arange(len(x)) / MODEL_RATE
    x = 0.80 * x + 0.28 * x * np.sin(2 * np.pi * 46 * t)[:, None]     # a hum that opens and shuts the throat
    ring = int(MODEL_RATE / 370)                                    # and plate that rings along
    for i in range(1, 5):
        x[ring * i:] += x[:-ring * i] * 0.34 ** i
    return ready(x)


VOICES = {"twins": (twins, CLOSE, "b"), "many": (many, HALL, "a")}    # English as in England, and as in America


# --- output -----------------------------------------------------------------------

def finished(clip, room):
    """Puts the voice in its room and brings it to the common loudness."""
    with tempfile.TemporaryDirectory() as scratch:
        dry, wet = Path(scratch) / "dry.wav", Path(scratch) / "wet.wav"
        soundfile.write(dry, clip, MODEL_RATE, subtype="PCM_16")
        subprocess.run(["ffmpeg", "-v", "error", "-y", "-i", dry, "-af", room, "-c:a", "pcm_f32le", wet], check=True)
        said = subprocess.run(["ffmpeg", "-hide_banner", "-nostats", "-i", wet, "-af", "ebur128", "-f", "null", "-"], check=True, capture_output=True, text=True).stderr
        x, _ = soundfile.read(wet)
    loud = float(re.findall(r"I:\s+(-?[\d.]+) LUFS", said)[-1])
    return x * min(10 ** ((LOUD - loud) / 20), PEAK / np.abs(x).max())


def main(folder, asked):
    torch.manual_seed(26)
    model = KModel(repo_id="hexgrad/Kokoro-82M", config=str(folder / "config.json"), model=str(folder / "kokoro-v1_0.pth")).eval()
    melody = Melody(model.decoder)
    heart, emma = (torch.load(folder / f"voices/{name}.pt", weights_only=True) for name in ("af_heart", "bf_emma"))
    who = [v for v in VOICES if v in asked] or list(VOICES)
    names = [n for n in asked if n not in VOICES]
    if unknown := [n for n in names if n not in LINES]:
        sys.exit(f"nobody says {', '.join(unknown)}")
    for voice in who:
        speaks, room, tongue = VOICES[voice]
        speak = KPipeline(lang_code=tongue, repo_id="hexgrad/Kokoro-82M", model=model)
        say = lambda text, share, speed: next(iter(speak(text, voice=share * heart + (1 - share) * emma, speed=paced(speed)))).audio.numpy()
        target = OUT / voice
        target.mkdir(parents=True, exist_ok=True)
        for old in target.glob("*.ogg"):
            if old.stem not in LINES:
                old.unlink()
        for name in names or LINES:
            text = LINES[name][list(VOICES).index(voice)]
            x = finished(speaks(say, melody, text), room)
            soundfile.write(target / f"{name}.ogg", x, RATE, format="OGG", subtype="VORBIS", compression_level=0.4)
            sounds = " ".join(next(iter(speak(s, voice=heart))).phonemes for s in sentences(text))
            print(f"{voice:5} {name:12} {len(x) / RATE:4.1f} s  {text}  /{sounds}/", flush=True)


if __name__ == "__main__":
    if len(sys.argv) < 2:
        sys.exit(__doc__)
    main(Path(sys.argv[1]).resolve(), sys.argv[2:])
