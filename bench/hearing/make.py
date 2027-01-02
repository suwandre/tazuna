"""Test recordings whose content is known, because it was made here. 24 kHz mono 16-bit WAV, no packages needed:
python3 make.py OUT (OUT/wav). The spoken ones need a Mac (`say`)."""
import math, random, struct, subprocess, wave, json, os, sys
HERE = os.path.dirname(os.path.abspath(__file__)); R = 24000; D = os.path.join(sys.argv[1] if len(sys.argv) > 1 else HERE, "wav"); os.makedirs(D, exist_ok=True); random.seed(4)
def quiet(s): return [0.0] * int(R * s)
def tone(f0, f1, secs, shape="sine", vol=.4, a=.005, d=None):
    out, ph, n = [], 0.0, int(R * secs)
    for i in range(n):
        t = i / n; f = f0 * (f1 / f0) ** t; ph += f / R; x = ph % 1
        v = {"sine": math.sin(2 * math.pi * x), "square": 1.0 if x < .5 else -1.0, "saw": 2 * x - 1, "tri": 4 * abs(x - .5) - 1}[shape]
        env = min(1, i / (R * a)) * (math.exp(-i / R / d) if d else min(1, (n - i) / (R * .01)))
        out.append(v * vol * env)
    return out
def noise(secs, vol, d, low):
    out, y = [], 0.0
    for i in range(int(R * secs)): y += low * (random.uniform(-1, 1) - y); out.append(y * vol * math.exp(-i / R / d))
    return out
def mix(*xs): n = max(map(len, xs)); return [sum(x[i] if i < len(x) else 0 for x in xs) for i in range(n)]
def at(s, x): return quiet(s) + x
N = lambda m: 440 * 2 ** ((m - 69) / 12)
def tune(notes, beat, shape="tri", vol=.3): return [v for m, b in notes for v in tone(N(m), N(m), beat * b, shape, vol, d=.5 * b)]
def say(text, voice):
    p = os.path.join(D, "_say.wav"); subprocess.run(["say", "-v", voice, "-o", p, "--data-format=LEI16@24000", text], check=True)
    w = wave.open(p); x = [v / 32768 for v in struct.unpack(f"<{w.getnframes()}h", w.readframes(w.getnframes()))]; os.remove(p); return x
def save(name, x):
    with wave.open(os.path.join(D, name + ".wav"), "w") as w:
        w.setnchannels(1); w.setsampwidth(2); w.setframerate(R); w.writeframes(b"".join(struct.pack("<h", int(max(-1, min(1, v)) * 32767)) for v in x))
STAR = [(60, 1), (60, 1), (67, 1), (67, 1), (69, 1), (69, 1), (67, 2), (65, 1), (65, 1), (64, 1), (64, 1), (62, 1), (62, 1), (60, 2)]
ODE = [(64, 1), (64, 1), (65, 1), (67, 1), (67, 1), (65, 1), (64, 1), (62, 1), (60, 1), (60, 1), (62, 1), (64, 1), (64, 1.5), (62, .5), (62, 2)]
hiss = lambda s, v: [random.uniform(-v, v) for _ in range(int(R * s))]
SET = {
    "jump": (at(.3, tone(220, 880, .22, "square", .25)) + quiet(.5), ["one short sound", "its pitch goes up"]),
    "coin": (at(.3, tone(N(83), N(83), .08, "square", .2) + tone(N(88), N(88), .5, "square", .2, d=.15)) + quiet(.4), ["two notes right after each other (a short one, then one that rings longer)", "the second is higher"]),
    "laser": (at(.2, tone(2400, 160, .35, "saw", .3)) + quiet(.5), ["one short sound", "its pitch falls"]),
    "explosion": (at(.4, noise(2.2, 2.6, .55, .12)) + quiet(.3), ["a noise like an explosion, thunder or a rumble, not a tone", "it is loud at the start and dies away"]),
    "silence": (quiet(4), ["nothing is heard; it is silent"]),
    "beeps": (at(.5, tone(1000, 1000, .12)) + quiet(.88) + tone(1000, 1000, .12) + quiet(1.38) + tone(1000, 1000, .12) + quiet(1.4), ["exactly three beeps", "at about 0.5, 1.5 and 3 s (each within 0.3 s)", "all of one pitch"]),
    "clipped": ([max(-.98, min(.98, 9 * v)) for v in tune(STAR[:7], .42, "sine", .35)], ["it is distorted, overdriven or clipped", "a simple tune of single notes"]),
    "star": (tune(STAR, .42), ["the tune is Twinkle, Twinkle, Little Star (or Ah vous dirai-je, or the alphabet song)", "no words are sung"]),
    "ode": (tune(ODE, .38, "square", .16), ["the tune is Beethoven's Ode to Joy", "it sounds like an old game console: a plain electronic tone"]),
    "speech": (at(.3, say("Level three complete. You found eleven of fourteen keys. Press any button to go on.", "Samantha")), ["the words: Level three complete. You found eleven of fourteen keys. Press any button to go on."]),
    "german": (at(.3, say("Das Spiel wurde gespeichert. Noch zwei Leben übrig.", "Anna")), ["the words: Das Spiel wurde gespeichert. Noch zwei Leben übrig.", "they are German"]),
    "over": (None, ["the words: The bridge is out, take the tunnel.", "a tune or notes play at the same time as the voice"]),
    "softer": (at(.3, tone(660, 660, .5, "tri", .5, d=.2)) + quiet(.8) + tone(660, 660, .5, "tri", .05, d=.2) + quiet(.6), ["the same sound twice", "the second is much quieter"]),
    "cutoff": (None, ["the words: Welcome back, commander. Your fleet is", "it ends in the middle of the sentence or a word"]),
    "lose": (at(.2, tune([(67, 1), (64, 1), (60, 1), (55, 3)], .28, "square", .18)) + quiet(.3), ["four notes", "each is lower than the one before", "it sounds sad, or like losing or game over, not like a win"]),
}
base = mix(tone(220, 220, 3.2, "sine", .16), tone(277, 277, 3.2, "sine", .12), tone(330, 330, 3.2, "sine", .12)); c = int(R * 1.7); base[c:c + 24] = [.95, -.95, .8, -.6] * 6
SET["click"] = (base, ["a steady chord or hum", "a click or pop in it, at about 1.7 s (within 0.4 s)"])
v = say("The bridge is out, take the tunnel.", "Daniel"); SET["over"] = (mix(at(.8, v), [x * .5 for x in tune(ODE, .3)]), SET["over"][1])
v = say("Welcome back, commander. Your fleet is waiting at the northern gate.", "Samantha"); SET["cutoff"] = (None, SET["cutoff"][1]); CUT = v
if __name__ == "__main__":
    # cut after "Your fleet is": the pause structure is found by saying only that much
    n = len(say("Welcome back, commander. Your fleet is", "Samantha")); SET["cutoff"] = (at(.2, CUT[:int(n * .93)]), SET["cutoff"][1])
    for k, (x, _) in SET.items(): save(k, x)
    json.dump({k: f for k, (_, f) in SET.items()}, open(os.path.join(HERE, "facts.json"), "w"), indent=1, ensure_ascii=False)
    print({k: round(len(x) / R, 1) for k, (x, _) in SET.items()})
