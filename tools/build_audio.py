"""Synthesises every sound and every piece of music in Apex. Nothing is sampled or downloaded.

Runs inside Blender, which brings numpy and a proper Vorbis encoder along:

    /Applications/Blender.app/Contents/MacOS/Blender -b --factory-startup --python-exit-code 1 --python tools/build_audio.py -- [name ...]
"""

import sys
from pathlib import Path

import aud
import numpy as np

RATE = 44_100
OUT = Path(__file__).resolve().parent.parent / "assets" / "audio"
TAU = 2 * np.pi
rng = np.random.default_rng(4711)


# --- building blocks --------------------------------------------------------------

def span(seconds):
    return np.arange(int(seconds * RATE)) / RATE


def sweep(freq):
    """A sine whose pitch follows an array of frequencies."""
    return np.sin(TAU * np.cumsum(freq) / RATE)


def glide(a, b, t, bend=1.0):
    k = np.clip(t / t[-1], 0, 1) ** bend
    return a * (b / a) ** k


def decay(t, half):
    return 0.5 ** (t / half)


def ramp(t, attack, release):
    return np.minimum(1, t / attack) * np.minimum(1, (t[-1] - t) / release)


def band(x, low, high, soft=0.35):
    """Filters in the frequency domain, with shoulders `soft` octaves wide."""
    f = np.fft.rfftfreq(len(x), 1 / RATE) + 1e-6
    keep = 1 / (1 + (low / f) ** (2 / soft)) / (1 + (f / high) ** (2 / soft))
    return np.fft.irfft(np.fft.rfft(x) * keep, len(x))


def hiss(n):
    return rng.standard_normal(n)


def clank(t, base, ratios, half):
    """Struck metal: partials that do not line up, the high ones dying first."""
    return sum(np.sin(TAU * base * r * t + i) * decay(t, half / (0.6 + 0.4 * r)) / (1 + 0.5 * i) for i, r in enumerate(ratios))


def level(x, peak=0.9):
    return x * peak / (np.abs(x).max() + 1e-9)


def squash(x, drive):
    return np.tanh(x * drive) / np.tanh(drive)


# --- effects ----------------------------------------------------------------------

def fire():
    t = span(0.26)
    body = sweep(glide(1650, 190, t, 0.45)) * decay(t, 0.045)
    ring = sweep(glide(3300, 900, t, 0.5)) * decay(t, 0.022) * 0.4
    snap = band(hiss(len(t)), 1800, 9000) * decay(t, 0.009) * 0.9
    thump = np.sin(TAU * 92 * t) * decay(t, 0.03) * 0.8
    return level(squash(body + ring + snap + thump, 1.6), 0.8)


def hit():
    t = span(0.42)
    x = clank(t, 310, [1, 1.47, 2.09, 2.83, 4.21, 5.67], 0.07) + band(hiss(len(t)), 500, 6000) * decay(t, 0.018) * 1.4
    return level(squash(x, 1.3), 0.85)


def shield():
    t = span(0.55)
    wobble = np.sin(TAU * 37 * t) * 6 * decay(t, 0.12)
    x = np.sin(TAU * 720 * t + wobble) * decay(t, 0.09) + np.sin(TAU * 1085 * t + wobble * 1.4) * decay(t, 0.06) * 0.6
    return level(x + band(hiss(len(t)), 2500, 9000) * decay(t, 0.03) * 0.3, 0.7)


def boom():
    t = span(3.0)
    roar = band(hiss(len(t)), 40, 900) * decay(t, 0.42) * 2.2
    drop = sweep(glide(120, 26, t, 0.35)) * decay(t, 0.55) * 1.6
    crack = band(hiss(len(t)), 900, 8000) * decay(t, 0.035) * 1.2
    # Late fragments, each a small burst of its own.
    bits = np.zeros(len(t))
    for _ in range(26):
        at = int(rng.uniform(0.08, 1.7) * RATE)
        s = span(0.12)
        burst = band(hiss(len(s)), rng.uniform(300, 900), rng.uniform(1500, 5000)) * decay(s, 0.012)
        bits[at:at + len(s)] += burst * rng.uniform(0.2, 0.9) * decay(at / RATE, 0.7)
    return level(squash(roar + drop + crack + bits, 1.8) * ramp(t, 0.001, 0.4), 0.95)


def hurt():
    t = span(0.5)
    x = sweep(glide(150, 45, t, 0.4)) * decay(t, 0.08) * 1.4 + band(hiss(len(t)), 80, 700) * decay(t, 0.05) + clank(t, 175, [1, 1.62, 2.71], 0.09) * 0.35
    return level(squash(x, 1.5), 0.85)


def scoop():
    t = span(0.55)
    draw = band(hiss(len(t)), 300, 2600) * np.exp(-((t - 0.13) / 0.07) ** 2) * 0.9
    knock = np.zeros(len(t))
    s = t[t >= 0.22] - 0.22
    knock[t >= 0.22] = clank(s, 230, [1, 1.51, 2.4], 0.05) + np.sin(TAU * 587 * s) * decay(s, 0.07) * 0.5 + np.sin(TAU * 880 * s) * decay(s, 0.09) * 0.35
    return level(draw + knock, 0.7)


def charge():
    t = span(4.0)
    k = t / t[-1]
    x = sum(sweep(glide(f, f * 4, t, 1.7)) * a for f, a in [(55, 1.0), (55.6, 0.9), (110.4, 0.5), (165, 0.3)])
    beat = 0.55 + 0.45 * np.sin(TAU * np.cumsum(2 + 20 * k ** 2) / RATE)
    air = band(hiss(len(t)), 600, 5000) * k ** 3 * 0.7
    return level((x * beat + air) * (0.15 + 0.85 * k ** 1.4) * ramp(t, 0.1, 0.03), 0.8)


def leap():
    t = span(3.4)
    whoosh = band(hiss(len(t)), 120, 2400) * np.exp(-((t - 0.35) / 0.5) ** 2) * 1.6
    fall = sweep(glide(880, 58, t, 0.3)) * decay(t, 0.4)
    bed = (sweep(66 + 5 * np.sin(TAU * 0.9 * t)) + sweep(99.4 + 4 * np.sin(TAU * 1.3 * t)) * 0.6) * ramp(t, 0.25, 1.2) * 0.8
    rush = band(hiss(len(t)), 900, 6000) * (0.5 + 0.5 * np.sin(TAU * 7 * t)) * ramp(t, 0.4, 1.4) * 0.35
    return level(squash(whoosh + fall + bed + rush, 1.3) * ramp(t, 0.002, 0.5), 0.9)


def arrive():
    t = span(2.4)
    out = band(hiss(len(t)), 90, 1500) * decay(t, 0.28) * 1.3 + sweep(glide(210, 41, t, 0.35)) * decay(t, 0.35)
    chime = sum(np.sin(TAU * f * t) * decay(t, 0.5) * a for f, a in [(440, 0.20), (659.3, 0.16), (987.8, 0.10)])
    return level((out + chime) * ramp(t, 0.002, 0.5), 0.8)


def clamp():
    t = span(1.9)
    x = np.zeros(len(t))
    for at, size in [(0.0, 1.0), (0.17, 0.7), (0.62, 0.9)]:
        s = t[t >= at] - at
        x[t >= at] += (clank(s, 118 * (1.2 - 0.2 * size), [1, 1.56, 2.23, 3.4, 4.9], 0.10) + sweep(glide(95, 38, s, 0.4)) * decay(s, 0.07) * 1.6 + band(hiss(len(s)), 200, 3500) * decay(s, 0.012)) * size
    s = t[t >= 0.8] - 0.8
    x[t >= 0.8] += band(hiss(len(s)), 2200, 9000) * decay(s, 0.24) * np.minimum(1, s / 0.04) * 0.5
    return level(squash(x, 1.4) * ramp(t, 0.001, 0.2), 0.85)


def launch():
    t = span(2.6)
    knock = clank(t, 128, [1, 1.7, 2.6, 3.9], 0.09) + sweep(glide(90, 40, t, 0.3)) * decay(t, 0.08) * 1.5
    vent = band(hiss(len(t)), 1800, 8000) * decay(t, 0.18) * 0.5
    surge = band(hiss(len(t)), 50, 650) * np.exp(-((t - 0.9) / 0.6) ** 2) * 1.8 + sweep(glide(48, 96, t, 0.6)) * np.exp(-((t - 1.0) / 0.6) ** 2)
    return level(squash(knock + vent + surge, 1.3) * ramp(t, 0.001, 0.4), 0.85)


def deny():
    t = span(0.34)
    x = np.where(t < 0.14, np.sin(TAU * 196 * t), np.sin(TAU * 155.6 * t)) * np.where(t < 0.14, decay(t, 0.06), decay(t - 0.14, 0.07))
    return level(squash(x, 1.5) * ramp(t, 0.004, 0.03), 0.55)


def coin():
    t = span(0.4)
    x = np.sin(TAU * 784 * t) * decay(t, 0.05)
    late = t >= 0.07
    s = t[late] - 0.07
    x[late] += np.sin(TAU * 1174.7 * s) * decay(s, 0.075) * 0.9 + np.sin(TAU * 2349 * s) * decay(s, 0.03) * 0.25
    return level(x * ramp(t, 0.002, 0.03), 0.5)


def click():
    t = span(0.07)
    return level((band(hiss(len(t)), 1200, 6000) * decay(t, 0.004) + np.sin(TAU * 520 * t) * decay(t, 0.010)) * ramp(t, 0.0005, 0.01), 0.4)


def alarm():
    t = span(1.25)
    x = np.zeros(len(t))
    for i in range(3):
        at = i * 0.36
        on = (t >= at) & (t < at + 0.32)
        s = t[on] - at
        x[on] += (np.sin(TAU * 466 * s) + 0.7 * np.sin(TAU * 622 * s) + 0.25 * np.sin(TAU * 1398 * s)) * ramp(s, 0.008, 0.12)
    return level(squash(x, 1.4), 0.6)


def wrap(n):
    """Noise that repeats without a seam."""
    return np.fft.irfft(np.fft.rfft(hiss(n)), n)


def engine():
    n = 4 * RATE
    t = np.arange(n) / RATE
    rumble = band(wrap(n), 35, 260) * 2.4 + band(wrap(n), 300, 1300) * 0.5
    # Whole numbers of cycles in four seconds, so the loop closes.
    hum = sum(np.sin(TAU * f * t + p) * a for f, p, a in [(55, 0, 0.6), (55.25, 1, 0.5), (110, 2, 0.3), (164.75, 3, 0.18)])
    return level(rumble / np.abs(rumble).max() + hum * 0.45, 0.8)


def station():
    n = 8 * RATE
    t = np.arange(n) / RATE
    air = band(wrap(n), 90, 700) * 1.2
    hum = sum(np.sin(TAU * f * t + p) * a * (1 + 0.3 * np.sin(TAU * t * k / 8 + p)) for f, p, a, k in [(49, 0, 0.5, 1), (98, 1, 0.4, 2), (147.125, 2, 0.2, 3), (220, 4, 0.08, 1)])
    return level(air / np.abs(air).max() * 0.6 + hum * 0.5, 0.6)


# --- music ------------------------------------------------------------------------

NOTES = {"C": 0, "D": 2, "E": 4, "F": 5, "G": 7, "A": 9, "B": 11}


def pitch(name):
    step = NOTES[name[0]] + name.count("#") - name[1:].count("b")
    return 440 * 2 ** ((step - 9) / 12 + int(name[-1]) - 4)


class Loop:
    """A stereo buffer that wraps around: a note rung out past the end lands at the beginning."""

    def __init__(self, bpm, bars, beats=4):
        self.beat = 60 / bpm
        self.beats = bars * beats
        self.n = int(self.beats * self.beat * RATE)
        self.dry = np.zeros((2, self.n))
        self.wet = np.zeros((2, self.n))

    def add(self, sound, beat, gain=1.0, pan=0.0, send=0.3):
        at = (int(beat * self.beat * RATE) + np.arange(len(sound))) % self.n
        for side, share in enumerate([np.cos((pan + 1) * np.pi / 4), np.sin((pan + 1) * np.pi / 4)]):
            np.add.at(self.dry[side], at, sound * gain * share)
            np.add.at(self.wet[side], at, sound * gain * share * send)

    def finish(self, hall=3.2, peak=0.8):
        t = np.arange(self.n) / RATE
        out = np.zeros_like(self.dry)
        for side in range(2):
            tail = band(hiss(self.n), 180, 5200) * decay(t, hall / 6) * np.minimum(1, t / 0.02)
            tail /= np.sqrt((tail ** 2).sum())
            # Convolving in a circle keeps the loop seamless.
            out[side] = self.dry[side] + np.fft.irfft(np.fft.rfft(self.wet[side]) * np.fft.rfft(tail), self.n) * 1.5
        out = squash(out / np.abs(out).max(), 1.15)
        return level(out, peak)


def pad(freq, seconds, bright=5.0, swell=1.2):
    t = span(seconds)
    x = np.zeros(len(t))
    for detune in (-0.0032, 0.0, 0.0037):
        f = freq * (1 + detune)
        phase = rng.uniform(0, TAU)
        for k in range(1, 13):
            if f * k > 9000:
                break
            open_up = np.exp(-k / (bright * (0.65 + 0.35 * np.sin(np.pi * t / t[-1]))))
            x += np.sin(TAU * f * k * t + phase * k) * open_up / k
    return x * ramp(t, swell, swell * 1.3) * 0.22


def pluck(freq, seconds=2.6, bite=6.0):
    t = span(seconds)
    x = sum(np.sin(TAU * freq * k * (1 + 0.00025 * k * k) * t) * decay(t, seconds / (3.2 + 1.7 * k)) * np.exp(-k / bite) for k in range(1, 12) if freq * k < 12000)
    return x * ramp(t, 0.004, 0.2) * 0.5


def glass(freq, seconds=4.0):
    t = span(seconds)
    x = np.sin(TAU * freq * t + 1.6 * np.sin(TAU * freq * 2.76 * t) * decay(t, 0.18)) * decay(t, 0.75) + np.sin(TAU * freq * 5.4 * t) * decay(t, 0.12) * 0.12
    return x * ramp(t, 0.003, 0.4) * 0.35


def reed(freq, seconds):
    """A breathy lead with a late, slow vibrato."""
    t = span(seconds)
    f = freq * (1 + 0.0045 * np.sin(TAU * 4.7 * t) * np.clip((t - 0.35) / 0.6, 0, 1))
    x = sum(np.sin(TAU * k * np.cumsum(f) / RATE) * a for k, a in [(1, 1.0), (2, 0.42), (3, 0.30), (4, 0.10), (5, 0.08)])
    return (x + band(hiss(len(t)), freq * 1.5, freq * 6) * 0.10) * ramp(t, 0.09, min(0.35, seconds / 3)) * 0.30


def bass(freq, seconds):
    t = span(seconds)
    x = np.sin(TAU * freq * t) + 0.45 * np.sin(TAU * freq * 2 * t) * decay(t, 0.5) + 0.15 * np.sin(TAU * freq * 3 * t) * decay(t, 0.2)
    return x * ramp(t, 0.012, 0.12) * decay(t, seconds) * 0.6


def drum(low=48, high=150, half=0.09, seconds=0.5):
    t = span(seconds)
    return squash(sweep(low + (high - low) * decay(t, 0.018)) * decay(t, half) + band(hiss(len(t)), 800, 4000) * decay(t, 0.004) * 0.4, 1.4)


def tick(half=0.018, low=5000, high=13000):
    t = span(0.16)
    return band(hiss(len(t)), low, high) * decay(t, half) * 0.5


def chime(names):
    return [pitch(n) for n in names.split()]


def title():
    """Under the Lamp. Wide and slow, a question that climbs and never quite answers."""
    m = Loop(62, 16)
    chords = ["D3 A3 E4 F4", "G2 D3 B3 E4", "Bb2 F3 D4 A4", "A2 E3 B3 D4", "D3 A3 C4 F4", "F2 C3 A3 G4", "G2 D3 Bb3 F4", "A2 E3 A3 C#4"]
    for i, c in enumerate(chords):
        notes = chime(c)
        for k, f in enumerate(notes):
            m.add(pad(f, 9.2 * m.beat, 4.0), i * 8 - 0.4, 0.62, (-0.6, 0.5, -0.25, 0.7)[k], 0.55)
        m.add(bass(notes[0] / (2 if notes[0] > 100 else 1), 7 * m.beat), i * 8, 0.55, 0, 0.1)
        # Broken chord on glass, leaving holes rather than filling every beat.
        for beat, k, g in [(1, 2, 0.5), (2.5, 3, 0.45), (5, 1, 0.35), (6.5, 3, 0.4)]:
            m.add(glass(notes[k] * 2), i * 8 + beat, g, np.sin(i * 2.1 + beat) * 0.7, 0.8)
    tune = [(8, "A4", 3), (11, "D5", 1), (12, "E5", 4), (17, "D5", 1), (18, "B4", 2), (20, "A4", 4), (26, "E5", 1.5), (27.5, "G5", 1.5), (29, "E5", 3),
            (40, "A4", 2), (42, "C5", 1), (43, "D5", 3), (47, "G5", 1), (48, "F5", 3), (51, "D5", 1), (52, "Bb4", 3), (56, "C#5", 2), (58, "E5", 5)]
    for beat, name, long in tune:
        m.add(reed(pitch(name), long * m.beat * 1.05), beat, 0.50, 0.08, 0.75)
    return m.finish(4.5, 0.75)


def drift():
    """Long Haul. Hardly music: room for the engines, with something moving far away."""
    m = Loop(54, 20)
    chords = ["E2 B2 F#3 G3", "C3 G3 D4 E4", "A2 E3 B3 C4", "F2 C3 G3 A3", "E2 B2 D4 G4"]
    for i, c in enumerate(chords):
        notes = chime(c)
        for k, f in enumerate(notes):
            m.add(pad(f, 18 * m.beat, 2.6, 4.0), i * 16 - 1, 0.6, (-0.7, 0.6, -0.3, 0.4)[k], 0.7)
        for beat in (0, 6, 7.5):
            m.add(bass(notes[0], 5 * m.beat), i * 16 + beat, 0.32, 0, 0.25)
        for beat, k, up in [(2, 3, 2), (3.5, 2, 2), (4.25, 3, 4), (9, 1, 4), (11.5, 3, 2), (13, 2, 4)]:
            m.add(glass(notes[k] * up, 5), i * 16 + beat, 0.26, np.cos(beat * 1.7 + i) * 0.85, 1.0)
        for beat in np.arange(0, 16, 2):
            m.add(drum(42, 80, 0.12), i * 16 + beat, 0.16 if beat % 4 else 0.24, 0, 0.5)
    return m.finish(6.0, 0.7)


def berth():
    """Lamps On. Warm and a little lopsided, five beats to the bar, for reading prices by."""
    m = Loop(88, 16, 5)
    chords = ["G2 D3 B3 F#4", "E2 B2 G3 D4", "C3 G3 E4 B4", "D3 A3 F#4 C5"]
    for bar in range(16):
        notes = chime(chords[bar // 2 % 4])
        root = notes[0]
        for beat, k, g in [(0, 0, 0.6), (1, 2, 0.35), (1.5, 3, 0.4), (2.5, 1, 0.4), (3, 2, 0.42), (4, 3, 0.36), (4.5, 1, 0.3)]:
            if (bar + int(beat * 2)) % 7 == 6:
                continue
            m.add(pluck(notes[k] * (2 if k else 1), 2.4, 4.5), bar * 5 + beat, g, (-0.45, 0.4, -0.2, 0.5)[k], 0.35)
        m.add(bass(root / (2 if root > 100 else 1), 2.6 * m.beat), bar * 5, 0.5, 0, 0.1)
        m.add(bass(notes[1] / 2, 1.6 * m.beat), bar * 5 + 3, 0.36, 0, 0.1)
        if bar % 2 == 0:
            for k, f in enumerate(notes[1:]):
                m.add(pad(f, 10.5 * m.beat, 2.4, 1.6), bar * 5, 0.30, (-0.6, 0.6, 0.0)[k], 0.5)
        for beat in (0, 1.5, 3, 4):
            m.add(tick(0.012), bar * 5 + beat, 0.10 if beat else 0.05, 0.35, 0.2)
        m.add(drum(55, 110, 0.06), bar * 5, 0.30, 0, 0.15)
        m.add(drum(70, 130, 0.05), bar * 5 + 3, 0.18, 0, 0.15)
    for beat, name, long in [(20, "B4", 2), (22, "D5", 1), (23, "F#5", 2), (25.5, "E5", 1.5), (27, "D5", 2.5), (30, "G5", 3), (33.5, "E5", 1.5), (35, "F#5", 3), (38, "A4", 2),
                             (60, "D5", 2), (62.5, "B4", 2.5), (65, "A4", 1.5), (66.5, "G4", 3), (70, "E5", 2), (72, "C5", 2.5), (75, "D5", 4)]:
        m.add(reed(pitch(name), long * m.beat), beat, 0.30, -0.12, 0.6)
    return m.finish(2.2, 0.7)


def fight():
    """Burrs Astern. Seven-beat ostinato over drums that will not settle."""
    m = Loop(144, 16, 7)
    roots = ["D2", "D2", "F2", "E2", "D2", "D2", "Bb1", "C2"]
    figure = [0, 12, 0, 15, 0, 12, 14, 0, 10, 0, 12, 0, 15, 17]
    for bar in range(16):
        root = pitch(roots[bar // 2])
        for i, step in enumerate(figure):
            f = root * 2 ** (step / 12)
            m.add(squash(pluck(f * 2, 0.45, 9.0), 1.6), bar * 7 + i / 2, 0.52 if step == 0 else 0.40, -0.3 if i % 2 else 0.3, 0.12)
        m.add(bass(root, 6.6 * m.beat), bar * 7, 0.55, 0, 0.05)
        for beat in (0, 2, 3.5, 5):
            m.add(drum(46, 170, 0.10), bar * 7 + beat, 0.85 if beat == 0 else 0.6, 0, 0.08)
        for beat in (1, 3, 4.5, 6) + ((6.5,) if bar % 4 == 3 else ()):
            t = span(0.3)
            m.add(band(hiss(len(t)), 600, 5000) * decay(t, 0.030) + np.sin(TAU * 190 * t) * decay(t, 0.03), bar * 7 + beat, 0.30, 0.15, 0.3)
        for i in range(14):
            m.add(tick(0.010), bar * 7 + i / 2, 0.20 if i % 2 else 0.10, -0.4, 0.1)
        if bar % 2 == 0:
            for k, r in enumerate((1, 1.5, 2.4)):
                m.add(pad(root * 2 * r, 14 * m.beat, 6.0, 0.7), bar * 7, 0.34, (-0.6, 0.6, 0.1)[k], 0.35)
    for beat, name, long in [(56, "A4", 3), (59, "Bb4", 1), (60, "A4", 3), (63, "F4", 2), (65, "E4", 5), (84, "D5", 3), (87, "C5", 1), (88, "Bb4", 3), (91, "A4", 3), (98, "G4", 3), (101, "Bb4", 4), (105, "C5", 6)]:
        m.add(squash(reed(pitch(name), long * m.beat), 1.8), beat, 0.42, 0.1, 0.45)
    return m.finish(1.6, 0.8)


EFFECTS = [fire, hit, shield, boom, hurt, scoop, charge, leap, arrive, clamp, launch, deny, coin, click, alarm, engine, station]
MUSIC = [title, drift, berth, fight]


def write(name, sound):
    OUT.mkdir(parents=True, exist_ok=True)
    sound = np.atleast_2d(sound)
    path = OUT / f"{name}.ogg"
    frames = np.ascontiguousarray(np.clip(sound.T, -1, 1).astype(np.float32))
    channels = aud.CHANNELS_MONO if len(sound) == 1 else aud.CHANNELS_STEREO
    aud.Sound.buffer(frames, RATE).write(str(path), RATE, channels, aud.FORMAT_FLOAT32, aud.CONTAINER_OGG, aud.CODEC_VORBIS, 192_000 if len(sound) == 2 else 112_000)
    print(f"{name:8} {sound.shape[1] / RATE:6.2f} s  peak {np.abs(sound).max():.2f}  rms {np.sqrt((sound ** 2).mean()):.3f}  seam {np.abs(sound[:, 0] - sound[:, -1]).max():.3f}  {path.stat().st_size // 1024} KB")


if __name__ == "__main__":
    wanted = sys.argv[sys.argv.index("--") + 1:] if "--" in sys.argv else []
    for make in EFFECTS + MUSIC:
        name = make.__name__ if make in EFFECTS else f"music_{make.__name__}"
        if not wanted or name in wanted:
            write(name, make())
