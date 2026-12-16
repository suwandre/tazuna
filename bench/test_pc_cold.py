import os
import tempfile
import unittest
from pathlib import Path

import pc_cold


class ColdTests(unittest.TestCase):
    def test_eviction_leaves_no_page_of_a_read_file_in_memory(self):
        with tempfile.TemporaryDirectory() as tmp:
            path = Path(tmp) / 'blob'
            path.write_bytes(os.urandom(4 << 20))
            path.read_bytes()
            shown, pages = pc_cold.resident(path)
            self.assertEqual(shown, pages)
            pc_cold.evict(path)
            self.assertEqual(pc_cold.share([path]), 0)
            self.assertEqual(pc_cold.resident(Path(tmp) / 'blob')[1], pages)

    def test_a_script_brings_its_package_and_interpreter(self):
        with tempfile.TemporaryDirectory() as tmp:
            stage, package = Path(tmp) / 'stage', Path(tmp) / 'lib/tool'
            (stage / 'bin').mkdir(parents=True)
            (package / 'dist').mkdir(parents=True)
            (package / 'package.json').write_text('{}')
            cli = package / 'dist/cli.js'
            cli.write_text('#!/usr/bin/env sh\n')
            (package / 'dist/dep.js').write_text('')
            (stage / 'bin/tool').symlink_to(cli)
            files = pc_cold.files_of(stage, 'tool')
            self.assertEqual(files[0].name, 'sh')
            self.assertEqual({f.name for f in files[1:]}, {'package.json', 'cli.js', 'dep.js'})
            binary = stage / 'bin/bin'
            binary.write_bytes(b'\xcf\xfa\xed\xfe')
            self.assertEqual(pc_cold.files_of(stage, 'bin'), [binary.resolve()])


if __name__ == '__main__':
    unittest.main()
