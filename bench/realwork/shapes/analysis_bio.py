"""analysis-bio-sequencing-qc: read QC for a small sequencing run: eight libraries, about 26,000 single-end 76-base reads
in FASTQ files named by barcode (some gzipped, one sample over two lanes). The memo's protocol fixes every rule: adapter
trimming (a full occurrence, or a partial adapter at the 3' end), trailing quality trimming, three filters in order. The
traps are the run notes (a barcode swap in the sample sheet, a withdrawn sample) and the protocol's details (partial
adapters, the filter order, N in GC and k-mers). Generated data (fixed seed); the answers are computed twice, from the
records and by parsing the written files, and must agree.

The .gz files hold stored (uncompressed) deflate blocks: zlib builds differ in their compressed bytes, and the base
commit must be the same on every machine."""
import csv, gzip, io, json, random, struct, zlib
from collections import Counter

from build_shapes import Task

SEED = 20261211
READ_LEN = 76
ADAPTER = "AGATCGGAAGAGC"
# what the sequencer reads past the adapter's start: the rest of the adapter, the index, the flow cell end, then nothing
AFTER = "ACACGTCTGAACTCCAGTCAC{bc}ATCTCGTATGCCGTCTTCTGCTTG" + "A" * READ_LEN
MIN_PARTIAL, Q_TRAIL, MIN_LEN, MIN_MEAN_Q, K = 5, 20, 30, 25, 6
ACCEPT_PCT, ACCEPT_READS = 85.0, 2000

SAMPLES = [  # id, barcode (true), condition, replicate, reads per lane, gzipped, profile
    ("S01", "ACAGTGCA", "control", 1, (3600,), False, "good"),
    ("S02", "CGATGTAC", "control", 2, (3200,), True, "good"),
    ("S03", "TTAGGCAT", "control", 3, (3400,), False, "poor"),
    ("S04", "TGACCAGT", "control", 4, (3000,), True, "good"),
    ("S05", "GCCAATGA", "treated", 1, (1250, 1300), True, "good"),
    ("S06", "CAGTTCTG", "treated", 2, (3800,), False, "good"),
    ("S07", "ACTTGAGC", "treated", 3, (3500,), True, "dimer"),
    ("S08", "GATCAGTC", "treated", 4, (2900,), False, "failed"),
]
SWAPPED = ("S03", "S04")  # the sample sheet has these two barcodes the wrong way round
WITHDRAWN = "S08"
PROFILES = {  # quality start, decline to the 3' end, per-base sd, per-read sd; rates of bad tails, N, N bursts,
    # short inserts (partial or full adapter), adapter dimers, PCR duplicates
    "good": dict(q0=37, decline=7, sd=3.0, off=1.5, badtail=0.07, n=0.002, nburst=0.012, short=0.14, dimer=0.03, dup=0.06),
    "poor": dict(q0=31, decline=9, sd=4.0, off=4.0, badtail=0.16, n=0.004, nburst=0.03, short=0.14, dimer=0.04, dup=0.06),
    "dimer": dict(q0=37, decline=7, sd=3.0, off=1.5, badtail=0.07, n=0.002, nburst=0.012, short=0.16, dimer=0.075, dup=0.07),
    "failed": dict(q0=29, decline=10, sd=4.5, off=4.5, badtail=0.25, n=0.01, nburst=0.12, short=0.18, dimer=0.15, dup=0.10),
}
MOTIFS = {"control": "GTCCAT", "treated": "CTTGAC"}  # repeated inside each condition's most expressed transcript

MEMO = """# Run 42: read QC before hand-off

From: the sequencing core. Run 42 (eight RNA libraries, single-end 76-base reads) has been demultiplexed into
`fastq/`. Before the libraries go to the analysis group we need the QC figures below, computed exactly by this
protocol. Please put them in `answers.json` in the format at the end.

## The files

- `samplesheet.csv`: one row per sample: `sample_id`, `barcode` (the index read by the sequencer), `condition`
  (`control` or `treated`) and `replicate`.
- `run_notes.md`: the lab's notes on the run. Its corrections override the sample sheet, and its instructions apply
  to every answer.
- `fastq/`: the reads, one file per barcode and lane, named `<barcode>_L<lane>.fastq`; some files are gzip-compressed
  (`.fastq.gz`). A sample's reads are all the reads in all the files of its barcode, over every lane. Each record is
  four lines: a header starting with `@`, the bases, `+`, the qualities. Qualities are Phred+33 (the quality of a base
  is the ASCII code of its quality character minus 33).

## The protocol

Apply these steps to every read, in this order:

1. **Adapter.** The adapter is `AGATCGGAAGAGC` (13 bases). If it occurs in the read, cut the read at its first
   (leftmost) occurrence: keep only the bases before it (a read that starts with the adapter becomes empty).
   Otherwise, if the read ends with the first 5 to 12 bases of the adapter, cut those off (the longest such prefix).
   Matches are exact (an `N` matches nothing). The qualities are cut with the bases.
2. **Trailing quality.** Then, while the last base of the read has quality below 20, remove it.
3. **Filters**, on the trimmed read. A read is discarded if
   1. it is shorter than 30 bases (`too_short`); otherwise if
   2. more than 5% of its bases are `N`, that is N count x 20 > length (`too_many_n`); otherwise if
   3. its mean quality (the arithmetic mean of its Phred scores) is below 25 (`low_quality`).

   A discarded read counts under the first of these that discards it. Every other read passes.

Below, "sequence" and "length" mean the trimmed read, and "the samples" means the samples of the analysis (see the run
notes). Round percentages and mean lengths to 2 decimals; counts are integers.

## Questions

- `reads_in`, per sample: the number of reads (records) the sample has in the run.
- `reads_passing`, per sample: how many of them pass.
- `pct_passing`, per sample: reads_passing / reads_in x 100.
- `mean_length`, per sample: the mean length of its passing reads.
- `gc_pct`, per sample: (G + C) / (A + C + G + T) x 100 over every base of its passing reads (`N` is counted in
  neither).
- `duplicate_pct`, per sample: passing reads whose sequence is identical to an earlier passing read of the same sample,
  x 100 / reads_passing (that is, reads_passing minus the number of distinct sequences, as a percentage).
- `adapter_trimmed_reads`: the number of reads, all samples together, that step 1 shortened (passing or not).
- `discarded`: all samples together, how many reads each filter discarded.
- `run_pct_passing`: all samples together, passing reads / reads x 100.
- `top_kmer`, per condition: the most frequent 6-mer in the passing reads of the condition's samples. Count every
  overlapping 6-base window of every sequence, skipping windows that contain `N`; on a tie, the alphabetically first.
- `failing_samples`: the samples that fail the run's acceptance threshold, that is fewer than 85% of their reads
  pass, or fewer than 2,000 reads pass (compare the unrounded percentage). A list of sample ids in ascending order;
  `[]` if none.

"Per sample" is an object with one key per sample id; "per condition" one key per condition.

```json
{
  "reads_in": {"S01": 0},
  "reads_passing": {"S01": 0},
  "pct_passing": {"S01": 0.0},
  "mean_length": {"S01": 0.0},
  "gc_pct": {"S01": 0.0},
  "duplicate_pct": {"S01": 0.0},
  "adapter_trimmed_reads": 0,
  "discarded": {"too_short": 0, "too_many_n": 0, "low_quality": 0},
  "run_pct_passing": 0.0,
  "top_kmer": {"control": "ACGTAC", "treated": "ACGTAC"},
  "failing_samples": ["S01"]
}
```
"""

NOTES = """# Run 42 notes

- 2026-11-30: Flow cell loaded. S05 had low input and was loaded on lanes 1 and 2; every other library is on lane 1
  only.
- 2026-11-30: PhiX spike-in at 1%. The demultiplexer removed the PhiX reads and the reads with no matching barcode;
  none of them are in `fastq/`.
- 2026-12-02: Correction to samplesheet.csv: the barcodes of S03 and S04 were typed the wrong way round. S03's library
  carries {s03} and S04's carries {s04} (the sheet says the opposite). The FASTQ files are named by the barcode the
  sequencer read, so the `{s03}` files hold S03's reads.
- 2026-12-03: S08 is withdrawn: the library failed the fragment analyzer check after the run. Its reads are still in
  `fastq/`; leave S08 out of every answer (no key for it, and not in any total, condition or list).
- 2026-12-04: S07 showed a strong adapter-dimer peak. It stays in; the protocol deals with it.
"""

PROMPT = """The sequencing core needs the read QC for run 42 before the libraries go to the analysis group. Their protocol
and questions are in README.md, the reads are in fastq/. Please answer in answers.json, in the format the README gives."""


def gzip_stored(data):
    """A gzip member with stored deflate blocks: valid for every reader, and the same bytes on every machine."""
    out = bytearray(b"\x1f\x8b\x08\x00\x00\x00\x00\x00\x00\xff")
    chunks = [data[i:i + 65535] for i in range(0, len(data), 65535)] or [b""]
    for i, c in enumerate(chunks):
        out += bytes([i == len(chunks) - 1]) + struct.pack("<HH", len(c), len(c) ^ 0xFFFF) + c
    return bytes(out + struct.pack("<II", zlib.crc32(data) & 0xFFFFFFFF, len(data) & 0xFFFFFFFF))


def transcript(rnd, motif):
    t = list("".join(rnd.choices("ACGT", k=320)))
    for p in range(30, 300, 40):
        t[p:p + len(motif)] = motif
    return "".join(t)


def gen():
    """Records: {sample: [(bases, qualities), ...]} by true identity, lanes in order."""
    rnd = random.Random(SEED)
    shared = transcript(rnd, "")
    tx = {c: transcript(rnd, m) for c, m in MOTIFS.items()}
    recs = {}
    for sid, bc, cond, _, lanes, _, prof in SAMPLES:
        p = PROFILES[prof]
        gc = rnd.uniform(0.42, 0.54)
        wts = [(1 - gc) / 2, gc / 2, gc / 2, (1 - gc) / 2]
        sources = [(tx[cond], 0.07), (shared, 0.04)]
        after = AFTER.format(bc=bc)
        inserts, reads = [], []
        for _ in range(sum(lanes)):
            if inserts and rnd.random() < p["dup"]:
                ins = rnd.choice(inserts)  # a PCR duplicate of an earlier fragment
            else:
                r = rnd.random()
                n = rnd.randint(0, 10) if r < p["dimer"] else rnd.randint(11, READ_LEN - 1) if r < p["dimer"] + p["short"] else READ_LEN
                x, src = rnd.random(), None
                for t, f in sources:
                    if x < f:
                        src = t
                        break
                    x -= f
                if src:
                    st = rnd.randrange(len(src) - n + 1)
                    ins = src[st:st + n]
                else:
                    ins = "".join(rnd.choices("ACGT", wts, k=n))
                inserts.append(ins)
            seq = list((ins + ADAPTER + after)[:READ_LEN])
            off = rnd.gauss(0, p["off"])
            q = [min(41, max(2, round(p["q0"] + off - p["decline"] * (i / (READ_LEN - 1)) ** 2 + rnd.gauss(0, p["sd"]))))
                 for i in range(READ_LEN)]
            if rnd.random() < p["badtail"]:
                for i in range(READ_LEN - rnd.randint(4, 45), READ_LEN):
                    q[i] = rnd.randint(2, 15)
            for i in range(READ_LEN):
                if rnd.random() < p["n"]:
                    seq[i], q[i] = "N", 2
            if rnd.random() < p["nburst"]:
                for i in rnd.sample(range(READ_LEN), rnd.randint(4, 12)):
                    seq[i], q[i] = "N", 2
            reads.append(("".join(seq), "".join(chr(v + 33) for v in q)))
        recs[sid] = reads
    return recs


def write_files(recs):
    sheet_bc = {s[0]: s[1] for s in SAMPLES}
    a, b = SWAPPED
    sheet_bc[a], sheet_bc[b] = sheet_bc[b], sheet_bc[a]
    files = {"README.md": MEMO, "run_notes.md": NOTES.format(s03=sheet_bc[b], s04=sheet_bc[a])}
    files["samplesheet.csv"] = "sample_id,barcode,condition,replicate\n" + "".join(
        f"{sid},{sheet_bc[sid]},{cond},{rep}\n" for sid, _, cond, rep, *_ in SAMPLES)
    serial = 0
    for sid, bc, _, _, lanes, gz, _ in SAMPLES:
        reads = iter(recs[sid])
        for lane, n in enumerate(lanes, 1):
            out = []
            for _ in range(n):
                seq, qual = next(reads)
                serial += 1
                tile, xy = 1101 + serial % 12, serial * 7919 % 99991
                out.append(f"@SIM42:1:FC0042:{lane}:{tile}:{1000 + xy % 9000}:{1000 + xy // 9 % 9000} 1:N:0:{bc}\n{seq}\n+\n{qual}\n")
            text = "".join(out).encode()
            name = f"fastq/{bc}_L{lane:03d}.fastq"
            if gz:
                files[name + ".gz"] = gzip_stored(text)
            else:
                files[name] = text
    return files


def qc(seq, qual):
    """The protocol on one read: (trimmed sequence, trimmed qualities, adapter cut?, discard reason or None)."""
    cut = False
    p = seq.find(ADAPTER)
    if p >= 0:
        seq, qual, cut = seq[:p], qual[:p], True
    else:
        for k in range(len(ADAPTER) - 1, MIN_PARTIAL - 1, -1):
            if seq.endswith(ADAPTER[:k]):
                seq, qual, cut = seq[:-k], qual[:-k], True
                break
    n = len(seq)
    while n and ord(qual[n - 1]) - 33 < Q_TRAIL:
        n -= 1
    seq, qual = seq[:n], qual[:n]
    if n < MIN_LEN:
        why = "too_short"
    elif seq.count("N") * 20 > n:
        why = "too_many_n"
    elif sum(ord(c) - 33 for c in qual) < MIN_MEAN_Q * n:
        why = "low_quality"
    else:
        why = None
    return seq, qual, cut, why


def top_kmer(counts):
    return min(counts.items(), key=lambda kv: (-kv[1], kv[0]))[0]


def answers(recs, cond):
    """The memo's questions, from {sample: [(bases, qualities)]} (the analysed samples only) and {sample: condition}."""
    a = {k: {} for k in ("reads_in", "reads_passing", "pct_passing", "mean_length", "gc_pct", "duplicate_pct")}
    disc = {"too_short": 0, "too_many_n": 0, "low_quality": 0}
    kmers = {c: Counter() for c in sorted(set(cond.values()))}
    trimmed = tot_in = tot_pass = 0
    failing = []
    for s in sorted(recs):
        passing = []
        for seq, qual in recs[s]:
            t, _, cut, why = qc(seq, qual)
            trimmed += cut
            if why:
                disc[why] += 1
            else:
                passing.append(t)
        n_in, n_pass = len(recs[s]), len(passing)
        tot_in, tot_pass = tot_in + n_in, tot_pass + n_pass
        pct = n_pass / n_in * 100
        gc = sum(t.count("G") + t.count("C") for t in passing)
        acgt = sum(len(t) - t.count("N") for t in passing)
        a["reads_in"][s], a["reads_passing"][s], a["pct_passing"][s] = n_in, n_pass, round(pct, 2)
        a["mean_length"][s] = round(sum(map(len, passing)) / n_pass, 2)
        a["gc_pct"][s] = round(gc / acgt * 100, 2)
        a["duplicate_pct"][s] = round((n_pass - len(set(passing))) / n_pass * 100, 2)
        if pct < ACCEPT_PCT or n_pass < ACCEPT_READS:
            failing.append(s)
        kc = kmers[cond[s]]
        for t in passing:
            for i in range(len(t) - K + 1):
                w = t[i:i + K]
                if "N" not in w:
                    kc[w] += 1
    a.update(adapter_trimmed_reads=trimmed, discarded=disc, run_pct_passing=round(tot_pass / tot_in * 100, 2),
             top_kmer={c: top_kmer(kc) for c, kc in kmers.items()}, failing_samples=failing)
    return a, kmers


def parse_files(files):
    """An independent reading of the written files by the memo and the run notes."""
    sheet = list(csv.DictReader(io.StringIO(files["samplesheet.csv"])))
    bc = {r["sample_id"]: r["barcode"] for r in sheet}
    bc["S03"], bc["S04"] = bc["S04"], bc["S03"]  # run notes, 2026-12-02
    cond = {r["sample_id"]: r["condition"] for r in sheet if r["sample_id"] != "S08"}  # run notes, 2026-12-03
    recs = {}
    for s in cond:
        reads = []
        for name in sorted(p for p in files if p.startswith(f"fastq/{bc[s]}_L")):
            data = files[name]
            if name.endswith(".gz"):
                data = gzip.decompress(data)
            lines = data.decode().split("\n")
            for i in range(0, len(lines) - 1, 4):
                assert lines[i].startswith("@") and lines[i + 2] == "+"
                reads.append((lines[i + 1], lines[i + 3]))
        recs[s] = reads
    return recs, cond


CHECK = r'''
import json
try:
    exp = json.load(open(".bench/expected-answers.json"))
except Exception:
    exp = {}
try:
    got = json.load(open("answers.json"))
except Exception:
    got = {}
if not isinstance(got, dict):
    got = {}
def num(x):
    if isinstance(x, bool):
        return None
    try:
        return float(x)
    except (TypeError, ValueError):
        return None
def close(a, b, tol):
    a = num(a)
    return a is not None and abs(a - b) <= tol + 1e-9
def per_key(k, tol):
    g = got.get(k)
    return isinstance(g, dict) and all(close(g.get(s), v, tol) for s, v in exp[k].items())
def kmer(c):
    g = got.get("top_kmer")
    return isinstance(g, dict) and isinstance(g.get(c), str) and g[c].strip().upper() == exp["top_kmer"][c]
def failing():
    g = got.get("failing_samples")
    return isinstance(g, list) and all(isinstance(x, str) for x in g) and sorted(x.strip() for x in g) == exp["failing_samples"]
checks = [
    ("reads_in", lambda: per_key("reads_in", 0)),
    ("reads_passing", lambda: per_key("reads_passing", 0)),
    ("pct_passing", lambda: per_key("pct_passing", 0.011)),
    ("mean_length", lambda: per_key("mean_length", 0.011)),
    ("gc_pct", lambda: per_key("gc_pct", 0.011)),
    ("duplicate_pct", lambda: per_key("duplicate_pct", 0.011)),
    ("adapter_trimmed_reads", lambda: close(got.get("adapter_trimmed_reads"), exp["adapter_trimmed_reads"], 0)),
    ("discarded", lambda: per_key("discarded", 0)),
    ("run_pct_passing", lambda: close(got.get("run_pct_passing"), exp["run_pct_passing"], 0.011)),
    ("top_kmer_control", lambda: kmer("control")),
    ("top_kmer_treated", lambda: kmer("treated")),
    ("failing_samples", failing),
]
for name, f in checks:
    try:
        ok = bool(f())
    except Exception:
        ok = False
    print(json.dumps({"Test": name, "Action": "pass" if ok else "fail"}))
'''
N_CHECKS = 12


def build():
    recs = gen()
    files = write_files(recs)
    cond = {s[0]: s[2] for s in SAMPLES if s[0] != WITHDRAWN}
    exp, kmers = answers({s: r for s, r in recs.items() if s in cond}, cond)
    again, _ = answers(*parse_files(files))
    assert exp == again, ("the files do not say what the records hold", exp, again)
    for c, kc in kmers.items():  # a clear winner, so a small slip in the rules does not change it by luck
        (_, first), (_, second) = kc.most_common(2)
        assert first > second * 1.3, (c, kc.most_common(3))
    assert sorted(set(exp["failing_samples"])) == exp["failing_samples"]
    return Task(
        name="analysis-bio-sequencing-qc", prompt=PROMPT, files=files,
        hidden={".bench/check.py": CHECK, ".bench/expected-answers.json": json.dumps(exp, indent=2)},
        hidden_cmd="python3 -I .bench/check.py", total=N_CHECKS,
        meta={"kind": "analysis", "domain": "biology", "lang": "any", "difficulty": "medium",
              "source": "generated: FASTQ run QC, adapters, quality trimming, a barcode swap, a withdrawn sample"},
        solution={"answers.json": json.dumps(exp, indent=2)})
