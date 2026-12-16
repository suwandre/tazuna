"""Checks a later run of a PC bench against the limit of the change it would undo (docs/pc_history.py).

    python3 bench/pc_regress.py --list
    python3 bench/pc_regress.py CHANGE OUT.jsonl [LABEL]

--list prints each change's key, shipped median, limit, power source and the command that measures it again. A check
reads OUT.jsonl, which that command wrote (rows labelled LABEL when it labels them), and compares the median of its
samples with the limit: exit 0 within it, 1 above it (a regression), 2 when there is nothing comparable. Run it on the
same Mac and power source as the shipped numbers; a run on another machine says nothing against these limits."""
import json
import sys
from pathlib import Path
from statistics import median

sys.path.insert(0, str(Path(__file__).resolve().parent.parent / 'docs'))
from pc_history import BY_KEY, CHANGES  # noqa: E402


def listing():
    lines = []
    for c in CHANGES:
        x = c.summary()
        unit = c.unit if c.unit.startswith('/') else ' ' + c.unit
        lines.append(f'{c.key}: {c.metric}, {x["after"]:.{c.digits}f}{unit} shipped in {c.version.split(" → ")[1]}, '
                     f'limit {x["limit"]:.{c.digits}f}{unit} ({c.conditions})\n    {c.command}')
    return '\n'.join(lines)


def check(key, path, wanted=None):
    """(exit code, message) for the rows in path against the change's limit."""
    if key not in BY_KEY:
        return 2, f'unknown change {key!r}; --list shows them'
    change = BY_KEY[key]
    try:
        rows = [json.loads(line) for line in Path(path).read_text(encoding='utf-8').splitlines() if line.strip()]
        values = change.samples(rows, wanted)
    except (OSError, ValueError, KeyError, TypeError) as error:
        return 2, f'{path}: {error}'
    if len(values) < 2:
        return 2, f'{path}: {len(values)} qualifying samples{f" labelled {wanted!r}" if wanted else ""}; need at least 2'
    shipped = change.summary()
    now = median(values)
    verdict = 'REGRESSION, above the limit of' if now > shipped['limit'] else 'within the limit of'
    unit = change.unit if change.unit.startswith('/') else ' ' + change.unit
    digits = change.digits
    message = (f'{change.metric}: {now:.{digits}f}{unit} over {len(values)} samples, {verdict} '
               f'{shipped["limit"]:.{digits}f}{unit} (shipped {shipped["after"]:.{digits}f}{unit}, {change.conditions})')
    return (1 if now > shipped['limit'] else 0), message


def main(args):
    if args == ['--list']:
        print(listing())
        return 0
    if len(args) not in (2, 3):
        print(__doc__.strip(), file=sys.stderr)
        return 2
    code, message = check(*args)
    print(message, file=sys.stderr if code == 2 else sys.stdout)
    return code


if __name__ == '__main__':
    sys.exit(main(sys.argv[1:]))
