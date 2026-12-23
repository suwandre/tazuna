from pathlib import Path
import tempfile
import unittest
from unittest.mock import patch

import pc_session as session


class SessionTests(unittest.TestCase):
    def test_rejects_unsupported_setup_or_length(self):
        for setups in ([], ['unknown'], ['tazuna', 'tazuna']):
            with self.assertRaises(ValueError):
                session.run(None, None, setups)
        for name, length in [('omp', 2), ('pi', 1), ('pi', 101)]:
            with self.assertRaises(ValueError):
                session.trial(None, name, length)

    def test_pi_persistence_and_clean_exit_required(self):
        with tempfile.TemporaryDirectory() as tmp, patch.object(session.pc, 'workspace') as workspace, \
                patch.object(session, 'simulate') as simulator, patch.object(session.screen, 'launch') as launch:
            root = Path(tmp)
            workspace.return_value.__enter__.return_value = (root / 'pi', root, root, {'TMPDIR': tmp})
            sim = simulator.return_value.__enter__.return_value
            sim.url = 'http://127.0.0.1:49332'
            launch.return_value = dict(exit_ms=12, remaining=0, preview='private', peak_mib=9)
            row = session.trial(root, 'pi', 2)
            self.assertNotIn('--no-session', launch.call_args.args[0])
            self.assertNotIn('preview', row)
            # The launch's peak was published as the session's under its old name.
            self.assertNotIn('peak_mib', row)
            self.assertEqual(row['launch_peak_mib'], 9)
            self.assertGreater(row['home_after_exit'], 0)
            for bad in (dict(exit_ms=None, remaining=0), dict(exit_ms=12, remaining=1), dict(error='failed')):
                launch.return_value = bad
                with self.assertRaises(ValueError):
                    session.trial(root, 'pi', 2)

    def test_pause_blocks_input(self):
        with patch.object(session.guard, 'PAUSE') as pause, patch.object(session.os, 'write') as write, \
                patch.object(session, 'simulate') as simulator:
            pause.exists.return_value = True
            fixture = simulator.return_value
            fixture.turns = 2
            with self.assertRaisesRegex(RuntimeError, 'paused'):
                session.conversation(None, None, None, fixture, None, None, 'chat')
            write.assert_not_called()


if __name__ == '__main__':
    unittest.main()
