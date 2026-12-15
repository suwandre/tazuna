"""Guard and timeout paths for the active footprint runner; no model calls."""
import subprocess, unittest
from unittest.mock import Mock, patch

import fp_current as fp


class FootprintTests(unittest.TestCase):
    def test_meter(self):
        for paused, abort, info, blocked in [
            (False, False, {'utilization': .1}, False), (True, False, {}, True), (False, True, {}, True),
            (False, False, None, True), (False, False, {'utilization': .7}, True),
            (False, False, {'utilization': .1, 'isUsingOverage': True}, True),
        ]:
            event = (1, {'rateLimitType': 'five_hour', **info}) if info is not None else None
            with self.subTest(info=info), patch.object(fp.guard, 'PAUSE') as pause, patch.object(fp.guard, 'ABORT') as stop, \
                    patch.object(fp.guard, 'PAUSE_AT', 70), patch.object(fp.guard, 'latest_event', return_value=event):
                pause.exists.return_value, stop.exists.return_value = paused, abort
                if blocked:
                    with self.assertRaises(RuntimeError):
                        fp.check_meter()
                else:
                    fp.check_meter()

    def test_block_during_run_kills_only_our_group(self):
        p = Mock(pid=1234); p.poll.return_value = None
        p.communicate.side_effect = subprocess.TimeoutExpired('test', 2)
        with patch.object(fp, 'check_meter', side_effect=[None, RuntimeError('paused')]), \
                patch.object(fp.subprocess, 'Popen', return_value=p) as start, patch.object(fp.os, 'killpg') as kill:
            with self.assertRaisesRegex(RuntimeError, 'paused'):
                fp.measured([], {}, True)
            self.assertTrue(start.call_args.kwargs['start_new_session'])
            kill.assert_called_once_with(p.pid, fp.signal.SIGKILL)
            p.wait.assert_called_once()

    def test_qwen_timeout_and_failed_sampler(self):
        p = Mock(pid=1234); p.poll.return_value = None
        p.communicate.side_effect = subprocess.TimeoutExpired('test', 2)
        with patch.object(fp, 'check_meter') as meter, patch.object(fp.subprocess, 'Popen', return_value=p), \
                patch.object(fp.os, 'killpg') as kill, patch.object(fp.time, 'monotonic', side_effect=[0, 181, 0]):
            with self.assertRaisesRegex(RuntimeError, 'exceeded'):
                fp.measured([], {}, False)
            kill.assert_called_once()
            p.poll.return_value = p.returncode = 2
            p.communicate.side_effect = None; p.communicate.return_value = ('', None)
            with self.assertRaisesRegex(RuntimeError, 'exited 2'):
                fp.measured([], {}, False)
            meter.assert_not_called()


if __name__ == '__main__':
    unittest.main()
