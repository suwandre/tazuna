"""tazuna's recordings by the name they always had: a week after its last line X.jsonl is kept as X.jsonl.gz (src/rec.rs)."""
import glob
import gzip
import os


def every(folder):
    """The path of each recording in `folder`, packed or not."""
    return sorted({f.removesuffix(".gz") for end in ("*.jsonl", "*.jsonl.gz") for f in glob.glob(os.path.join(glob.escape(str(folder)), end))})


def read(path):
    """A recording to read through as bytes. A plain file that is there is the one that counts, as in tazuna."""
    try:
        return open(path, "rb")
    except FileNotFoundError:
        if not os.path.exists(f"{path}.gz"):
            raise
        return gzip.open(f"{path}.gz")
