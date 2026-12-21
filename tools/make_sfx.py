#!/usr/bin/env python3
"""Synthesizes the weapon sound effects into assets/audio/*.ogg.

Usage: python3 tools/make_sfx.py [name ...]   (default: every sound)

Only the standard library and ffmpeg are needed; ffmpeg's built-in Vorbis
encoder writes the OGG files, as it did for the other sounds. Each sound
is built from oscillators and filtered noise with a fixed random seed, so a
run always writes the same audio. `beam_hum` is a seamless 2.0 s loop: every
partial completes a whole number of periods.
"""

import math
import random
import struct
import subprocess
import sys
import tempfile
import wave
from pathlib import Path

RATE = 44100
OUT = Path(__file__).resolve().parent.parent / "assets" / "audio"
TAU = 2 * math.pi


def samples(secs):
    return int(secs * RATE)


def env(t, attack, decay):
    """Fast attack, exponential decay."""
    if t < attack:
        return t / attack
    return math.exp(-(t - attack) / decay)


def lowpass(signal, cutoff):
    a = 1 - math.exp(-TAU * cutoff / RATE)
    out, y = [], 0.0
    for x in signal:
        y += a * (x - y)
        out.append(y)
    return out


def highpass(signal, cutoff):
    low = lowpass(signal, cutoff)
    return [x - l for x, l in zip(signal, low)]


def bandpass(signal, low, high):
    return lowpass(highpass(signal, low), high)


def noise(rng, n):
    return [rng.uniform(-1, 1) for _ in range(n)]


def sweep(f0, f1, n, curve=1.0):
    """Phase of a sine gliding from f0 to f1 over n samples."""
    phase, out = 0.0, []
    for i in range(n):
        k = (i / max(1, n - 1)) ** curve
        phase += TAU * (f0 + (f1 - f0) * k) / RATE
        out.append(phase)
    return out


def mix(*parts):
    n = max(len(p) for p in parts)
    return [sum(p[i] for p in parts if i < len(p)) for i in range(n)]


def fade(signal, secs_in=0.002, secs_out=0.01):
    a, b, n = samples(secs_in), samples(secs_out), len(signal)
    return [
        x * min(1.0, i / a if a else 1.0, (n - 1 - i) / b if b else 1.0)
        for i, x in enumerate(signal)
    ]


# --- the sounds -------------------------------------------------------------


def flare_shot(rng):
    """Phoenix: a short breath of flame with a soft low thump."""
    n = samples(0.15)
    hiss = bandpass(noise(rng, n), 900, 4200)
    body = [math.sin(p) for p in sweep(190, 95, n)]
    crackle = [rng.uniform(-1, 1) if rng.random() < 0.012 else 0.0 for _ in range(n)]
    return [
        0.55 * h * env(i / RATE, 0.006, 0.045)
        + 0.5 * b * env(i / RATE, 0.002, 0.03)
        + 0.5 * c * env(i / RATE, 0.0, 0.06)
        for i, (h, b, c) in enumerate(zip(hiss, body, lowpass(crackle, 5000)))
    ]


def rail_shot(rng):
    """Peregrine: a bright electric snap that falls in pitch."""
    n = samples(0.13)
    zap = [math.sin(p) + 0.35 * math.sin(3 * p) for p in sweep(3200, 700, n, 0.5)]
    click = highpass(noise(rng, n), 3000)
    return [
        0.55 * z * env(i / RATE, 0.001, 0.04) + 0.35 * c * env(i / RATE, 0.0, 0.006)
        for i, (z, c) in enumerate(zip(zap, click))
    ]


def wave_shot(rng):
    """Manta: a round, watery bloop with a wobble."""
    n = samples(0.17)
    phase, out = 0.0, []
    for i in range(n):
        t = i / RATE
        f = 520 - 260 * (t / 0.17) + 40 * math.sin(TAU * 28 * t)
        phase += TAU * f / RATE
        out.append(math.sin(phase) * env(t, 0.008, 0.05))
    swish = bandpass(noise(rng, n), 300, 1500)
    return [0.75 * o + 0.18 * s * env(i / RATE, 0.01, 0.04) for i, (o, s) in enumerate(zip(out, swish))]


def slug_shot(rng):
    """Valkyrie: a heavy cannon thump with a metal clack."""
    n = samples(0.2)
    boom = [math.sin(p) for p in sweep(130, 48, n, 0.6)]
    clack = bandpass(noise(rng, n), 1500, 6000)
    rumble = lowpass(noise(rng, n), 300)
    return [
        0.8 * b * env(i / RATE, 0.002, 0.06)
        + 0.45 * c * env(i / RATE, 0.0, 0.008)
        + 0.9 * r * env(i / RATE, 0.004, 0.05)
        for i, (b, c, r) in enumerate(zip(boom, clack, rumble))
    ]


def firefly_shot(rng):
    """Dragonfly: two quick insect chirps."""
    n = samples(0.11)
    out = []
    for i in range(n):
        t = i / RATE
        a = math.sin(TAU * 2100 * t) * env(t, 0.002, 0.012)
        t2 = t - 0.035
        b = math.sin(TAU * 2700 * t2) * env(t2, 0.002, 0.014) if t2 > 0 else 0.0
        trill = 0.6 + 0.4 * math.sin(TAU * 140 * t)
        out.append((a + 0.8 * b) * trill)
    air = highpass(noise(rng, n), 5000)
    return [o * 0.7 + 0.06 * a * env(i / RATE, 0.0, 0.02) for i, (o, a) in enumerate(zip(out, air))]


def ricochet_ping(rng):
    """RICOCHET: a metallic ping that bends down as it rings."""
    n = samples(0.26)
    partials = [(2350, 1.0, 0.07), (3870, 0.6, 0.05), (5610, 0.35, 0.03)]
    out = [0.0] * n
    for f, amp, decay in partials:
        for i, p in enumerate(sweep(f, f * 0.86, n, 0.7)):
            out[i] += amp * math.sin(p) * env(i / RATE, 0.0008, decay)
    tick = highpass(noise(rng, n), 4000)
    return [0.5 * o + 0.3 * t * env(i / RATE, 0.0, 0.003) for i, (o, t) in enumerate(zip(out, tick))]


def arc_crackle(rng):
    """ARC: a burst of electric crackle over a mains-like buzz."""
    n = samples(0.32)
    sparks = [rng.uniform(-1, 1) if rng.random() < 0.04 else 0.0 for _ in range(n)]
    sparks = highpass(sparks, 1200)
    out = []
    for i in range(n):
        t = i / RATE
        buzz = sum(math.sin(TAU * 120 * k * t) / k for k in range(1, 9, 2))
        gate = 1.0 if math.sin(TAU * 37 * t + 3 * math.sin(TAU * 11 * t)) > -0.3 else 0.25
        out.append((0.25 * buzz + 1.2 * sparks[i]) * gate * env(t, 0.003, 0.11))
    return out


def bloom_pop(rng):
    """BLOOM: a soft, swelling pop like a bubble of light bursting."""
    n = samples(0.28)
    bubble = [math.sin(p) for p in sweep(340, 110, n, 0.5)]
    burst = lowpass(noise(rng, n), 1800)
    sparkle = [math.sin(TAU * 1600 * i / RATE) * math.sin(TAU * 13 * i / RATE) for i in range(n)]
    return [
        0.7 * b * env(i / RATE, 0.004, 0.07)
        + 1.1 * u * env(i / RATE, 0.001, 0.035)
        + 0.12 * s * env(i / RATE, 0.02, 0.08)
        for i, (b, u, s) in enumerate(zip(bubble, burst, sparkle))
    ]


def well_hum(rng):
    """SINGULARITY: a deep, beating hum that rises while the well pulls (1.6 s)."""
    secs = 1.6
    n = samples(secs)
    air = bandpass(noise(rng, n), 200, 900)
    out, p1, p2, p3 = [], 0.0, 0.0, 0.0
    for i in range(n):
        t = i / RATE
        rise = t / secs
        f = 52 + 22 * rise
        p1 += TAU * f / RATE
        p2 += TAU * (f * 1.012) / RATE
        p3 += TAU * (f * 2.01) / RATE
        tone = math.sin(p1) + 0.8 * math.sin(p2) + 0.35 * math.sin(p3) + 0.15 * math.sin(3 * p1)
        swell = min(1.0, t / 0.25) * min(1.0, (secs - t) / 0.12)
        out.append((0.45 * tone + 0.5 * air[i] * (0.3 + rise)) * swell)
    return out


def well_collapse(rng):
    """SINGULARITY: the well snaps shut, a sucking rise and then a deep boom."""
    n = samples(0.65)
    suck_n = samples(0.12)
    suck = bandpass(noise(rng, suck_n), 600, 5000)
    suck = [x * (i / suck_n) ** 2 for i, x in enumerate(suck)]
    boom_n = n - suck_n
    boom = [math.sin(p) for p in sweep(95, 32, boom_n, 0.5)]
    rumble = lowpass(noise(rng, boom_n), 220)
    tail = [
        0.9 * b * env(i / RATE, 0.002, 0.16) + 1.6 * r * env(i / RATE, 0.004, 0.2)
        for i, (b, r) in enumerate(zip(boom, rumble))
    ]
    return [0.6 * x for x in suck] + tail


def beam_hum(rng):
    """AURORA: a shimmering beam hum, a seamless 2.0 s loop."""
    secs = 2.0
    n = samples(secs)
    # Every frequency is a multiple of 0.5 Hz, so each completes whole periods.
    partials = [(110.0, 1.0), (165.0, 0.45), (220.5, 0.5), (330.0, 0.22), (441.0, 0.12), (880.0, 0.05)]
    out = []
    for i in range(n):
        t = i / RATE
        shimmer = 0.75 + 0.25 * math.sin(TAU * 3.0 * t) * math.sin(TAU * 0.5 * t)
        tone = sum(a * math.sin(TAU * f * t + 1.3 * k) for k, (f, a) in enumerate(partials))
        out.append(tone * shimmer)
    return out


SOUNDS = {
    "flare_shot": flare_shot,
    "rail_shot": rail_shot,
    "wave_shot": wave_shot,
    "slug_shot": slug_shot,
    "firefly_shot": firefly_shot,
    "ricochet_ping": ricochet_ping,
    "arc_crackle": arc_crackle,
    "bloom_pop": bloom_pop,
    "well_hum": well_hum,
    "well_collapse": well_collapse,
    "beam_hum": beam_hum,
}

LOOPS = {"beam_hum"}


# Mean level (dBFS) of each sound, in line with the other files in assets/audio:
# the ship's own shots sit low like `shot` (-28 dB), effects like `hit` (-22 dB).
LEVELS = {
    "flare_shot": -27, "rail_shot": -27, "wave_shot": -27, "slug_shot": -25, "firefly_shot": -28,
    "ricochet_ping": -25, "arc_crackle": -23, "bloom_pop": -22,
    "well_hum": -22, "well_collapse": -20, "beam_hum": -24,
}


def normalize(signal, level_db, peak=0.89):
    """Scales to a mean (RMS) level in dBFS, never past `peak`."""
    rms = math.sqrt(sum(x * x for x in signal) / len(signal)) or 1.0
    gain = 10 ** (level_db / 20) / rms
    top = max(abs(x) for x in signal) or 1.0
    gain = min(gain, peak / top)
    return [x * gain for x in signal]


def write_wav(path, signal):
    with wave.open(str(path), "wb") as out:
        out.setnchannels(2)
        out.setsampwidth(2)
        out.setframerate(RATE)
        frames = bytearray()
        for x in signal:
            v = int(max(-1.0, min(1.0, x)) * 32767)
            frames += struct.pack("<hh", v, v)
        out.writeframes(bytes(frames))


def main(names):
    unknown = [name for name in names if name not in SOUNDS]
    if unknown:
        sys.exit(f"unknown sounds: {', '.join(unknown)} (known: {', '.join(SOUNDS)})")
    OUT.mkdir(parents=True, exist_ok=True)
    with tempfile.TemporaryDirectory() as tmp:
        for index, name in enumerate(names or SOUNDS):
            rng = random.Random(1000 + list(SOUNDS).index(name))
            signal = normalize(SOUNDS[name](rng), LEVELS[name])
            if name not in LOOPS:
                signal = fade(signal)
            wav = Path(tmp) / f"{name}.wav"
            write_wav(wav, signal)
            target = OUT / f"{name}.ogg"
            subprocess.run(
                ["ffmpeg", "-loglevel", "error", "-y", "-i", str(wav),
                 "-c:a", "vorbis", "-strict", "-2", "-q:a", "5", "-ar", "44100", "-ac", "2", str(target)],
                check=True,
            )
            print(f"{target.relative_to(OUT.parent.parent)}  {len(signal) / RATE:.2f} s")


if __name__ == "__main__":
    main(sys.argv[1:])
