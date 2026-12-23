"""Installed files on the staged M5 Mac: python3 bench/pc_storage.py STAGING_DIR

Logical bytes of regular files, once per inode within each install. Shared interpreters
are separate, not incremental disk usage. No links followed below the package root.
"""
import json
from pathlib import Path
import shutil
import stat
import sys

from pc_preflight import CLIS, argv, staged


def size(*paths):
    seen = set()

    def visit(path):
        s = path.lstat()
        if stat.S_ISDIR(s.st_mode):
            return sum(visit(child) for child in path.iterdir())
        key = s.st_dev, s.st_ino
        if not stat.S_ISREG(s.st_mode) or key in seen:
            return 0
        seen.add(key)
        return s.st_size

    return sum(visit(path) for path in paths)


def windows_inventory(root, name):
    """windows/install.sh gives each CLI a folder of its own; node and Python are shared, so apart."""
    command = [Path(part) for part in argv(staged(root, name))]
    folder = root / 'tools' / name
    runtime = command[0] if len(command) > 1 else None
    if config := next(folder.glob('*/pyvenv.cfg'), None):
        home = dict(line.split(' = ', 1) for line in config.read_text().splitlines() if ' = ' in line)['home']
        runtime = Path(home).resolve()
    return {'setup': name, 'entry_bytes': command[-1].stat().st_size, 'installed_bytes': size(folder),
            'external_runtime_bytes': size(runtime) if runtime else 0, 'archive_bytes': None}


def inventory(root, name):
    if sys.platform == 'win32':
        return windows_inventory(root, name)
    exe = (root / 'bin' / name).resolve(strict=True)
    tools = root / 'tools'
    paths = [exe]
    runtime = None
    if name in ('opencode', 'codex', 'freehand', 'aider', 'vibe', 'kilo', 'cline'):
        paths = [exe.parents[1]]
    elif name == 'pi':
        paths = [exe.parents[2]]
    elif name in ('gemini', 'copilot', 'qwen', 'kimi', 'cursor-agent'):
        folder = {'gemini': 'gemini-cli', 'qwen': 'qwen-code', 'cursor-agent': 'cursor'}.get(name, name)
        paths = [tools / folder]
    elif name == 'dsh':
        paths = [next(p for p in exe.parents if p.suffix == '.app')]
    elif name == 'hermes':
        paths += [tools / 'hermes/.hermes' / part for part in ('hermes-agent', 'installs', 'tools', 'plugins')]
    if name in ('freehand', 'aider', 'vibe'):
        runtime = (exe.parent / 'python').resolve(strict=True).parents[1]
        if not (runtime.name.startswith('cpython-') or runtime.parent.name == 'Versions'):
            raise ValueError('unknown Python install layout')
    elif name in ('kilo', 'cline', 'pi', 'gemini', 'copilot', 'qwen', 'kimi'):
        node = shutil.which('node')
        if not node:
            raise FileNotFoundError('node')
        runtime = Path(node).resolve()
    archives = {'crush': 'crush_1.0.0_Darwin_arm64', 'cursor-agent': 'cursor',
                'dirge': 'dirge-aarch64-apple-darwin', 'goose': 'goose-aarch64-apple-darwin', 'maki': 'maki'}
    archive = root / 'setup' / (archives.get(name, '') + '.tar.gz')
    return {'setup': name, 'entry_bytes': exe.stat().st_size, 'installed_bytes': size(*paths),
            'external_runtime_bytes': size(runtime) if runtime else 0,
            'archive_bytes': archive.stat().st_size if name in archives and archive.is_file() else None}


if __name__ == '__main__':
    if len(sys.argv) != 2 or not (Path(sys.argv[1]) / 'bin').is_dir():
        sys.exit(__doc__)
    for cli in CLIS:
        if sys.platform == 'win32' and not staged(Path(sys.argv[1]), cli).is_file():
            continue  # not part of the Windows round
        print(json.dumps(inventory(Path(sys.argv[1]), cli)), flush=True)
