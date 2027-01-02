# Listening

How well a model that hears tells one that does not what is in a recording (`src/hear.rs`, the `hear` tool and `tazuna hear FILE`).

- `make.py OUT` makes 16 recordings of known content, 0.3 to 9 s each: game sounds, tunes, speech in two languages, and faults (a click in a hum, clipping, a sentence cut off, a repeat that is softer). `facts.json` holds what is true of each, 32 details in all.
- `run.py TAZUNA OUT ROUTE… --runs 2` picks each listener as the user does, by its test sound, and has every recording described with no question that gives anything away. A route is the id from the list: `subrouter:gpt-6-3-astra`. It uses your own keys, in homes of its own.
- `grade.py OUT` has Opus 5.6 judge the descriptions beside the details, blind: no model names, shuffled.
- `leading.py TAZUNA OUT ROUTE…` asks ten questions that expect something wrong, to see who agrees.

## 2026-12-29, 16 recordings twice

| Listener | Details right (of 32) | False claims | A recording | Time |
|---|---:|---:|---:|---:|
| GPT-6.3 Astra through SubRouter | 31 and 31 | 1 and 1 | $0.00018 | 7.5 s |
| Gemini Helium through Mortera | 26 and 27 | 3 and 4 | $0.00078 | 12.9 s |
| Gemini 4 Argon through Mortera | 25 and 22 | 5 and 6 | $0.0035 | 11.5 s |
| Qwen 3.8 Omni Flash through Mortera | 21 and 19 | 8 and 6 | $0.00006 | 10.2 s |

128 calls for $0.146, none lost. The judge cost $0.45 at API prices, on the plan.

**A way can lose the sound.** Mortera's GPT-6.3 Astra, and most of Antseed's sellers of it, take the recording, drop it and answer anyway. Therefore the test sound: five tones, each rising or falling, in one of twelve orders. Of Antseed's sellers only the cheapest heard reliably; through SubRouter none of 80 calls was lost.

**A question can put words in its mouth.** Ten questions that expect something wrong, twice each:

| | Answer first | What it hears first, the answer last |
|---|---:|---:|
| GPT-6.3 Astra | 18 of 20 contradict | **20 of 20** |
| Gemini Helium | 10 of 20 | 14 of 20 |

The tool uses the second way and moves the answer to the top.
