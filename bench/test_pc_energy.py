import ctypes as c
import io
import json
from pathlib import Path
import plistlib
import sys
import tempfile
import unittest
from unittest.mock import patch

import pc_energy as energy
from pc_mac import EnergyUsage, Usage


class EnergyTests(unittest.TestCase):
    def test_v6_prefix_and_energy_units(self):
        self.assertEqual(EnergyUsage.start.offset, Usage.start.offset)
        self.assertEqual(EnergyUsage.energy_nj.offset, 336)
        self.assertEqual(c.sizeof(EnergyUsage), 464)
        sample = dict(rss_mib=14, footprint_mib=4, processes=1, threads=1, fds=12,
                      interrupt_wakes=5, package_wakes=0, switches=4, read=0, written=0,
                      energy_nj=99_000_000, cpu_ms=500)
        after = dict(sample, energy_nj=114_000_000, interrupt_wakes=1805, cpu_ms=551)
        stats = energy.process_metrics([sample, after], 30)
        self.assertEqual(stats['energy_mj'], 15)
        self.assertEqual(stats['process_mw'], .5)
        self.assertEqual(stats['interrupt_wakes_s'], 60)
        self.assertEqual(stats['cpu_pct'], .17)
        phase = energy.work.phase([(0, sample), (30, after)], 0, 30)
        self.assertEqual(phase['process_mw'], .5)
        with self.assertRaises(ValueError):
            energy.process_metrics([after, sample], 30)
        with self.assertRaises(ValueError):
            energy.process_metrics([sample, after], 0)

    def test_meter_boundaries_not_instantaneous_samples(self):
        before = dict(stamp=500, count=1000, load=20000, errors=0)
        after = dict(stamp=560, count=1060, load=500000, errors=0)
        self.assertEqual(energy.system_watts(before, after, 59), 8)
        for invalid in (before, dict(after, count=900), dict(after, load=1), dict(after, errors=1),
                        dict(after, stamp=600), dict(after, count=1056)):
            with self.assertRaisesRegex(ValueError, 'battery interval'):
                energy.system_watts(before, invalid, 60)
        with self.assertRaises(ValueError):
            energy.system_watts(before, after, 180)

    def test_no_charging_low_battery_or_identifiers(self):
        raw = dict(ExternalConnected=False, IsCharging=False, CurrentCapacity=54, UpdateTime=42,
                   Serial='private', PowerTelemetryData=dict(SystemLoadAccumulatorCount=6,
                   AccumulatedSystemLoad=9000, PowerTelemetryErrorCount=0))
        with patch.object(energy.subprocess, 'check_output') as read:
            read.return_value = plistlib.dumps([raw])
            self.assertEqual(energy.battery(), dict(percent=54, stamp=42, count=6, load=9000, errors=0))
            for bad in (dict(raw, ExternalConnected=True), dict(raw, IsCharging=True),
                        dict(raw, CurrentCapacity=45), dict(raw, CurrentCapacity=101)):
                read.return_value = plistlib.dumps([bad])
                with self.assertRaises(RuntimeError):
                    energy.battery()

    def test_quiet_filter(self):
        with patch.object(energy.subprocess, 'check_output', return_value=b'"HIDIdleTime" = 40000000000') as read:
            self.assertIsNone(energy.quiet_reason(30, energy.input_idle(), [1, 2], .5))
            read.return_value = b'unknown'
            with self.assertRaises(RuntimeError):
                energy.input_idle()
        for idle, load, gap in [(34, [1], .5), (90, [1, 3.5], .5), (90, [2.1, 2.2], .5),
                                (90, [1], 5), (90, [], .5)]:
            self.assertIsNotNone(energy.quiet_reason(30, idle, load, gap))

    def test_alternating_control(self):
        self.assertEqual(energy.order(['pi'], 1, True), ['control', 'pi'])
        self.assertEqual(energy.order(['pi'], 2, True), ['pi', 'control'])
        self.assertEqual(energy.order(['pi', 'claude'], 2, False), ['claude', 'pi'])

    def test_cli_rejects_invalid_combinations(self):
        with tempfile.TemporaryDirectory() as tmp, patch.object(sys, 'platform', 'darwin'), \
                patch.object(sys, 'stderr', io.StringIO()):
            args = [tmp, str(Path(tmp) / 'out')]
            with self.assertRaises(SystemExit):
                energy.main(args)
            (Path(tmp) / 'bin').mkdir()
            for extra in (['--rounds', '0'], ['--rounds', '11'], ['--active', '--battery'],
                          ['--battery', 'pi', 'claude'], ['unknown'], ['tazuna', 'tazuna']):
                with self.assertRaises(SystemExit):
                    energy.main(args + extra)

    def test_cli_resume_records_exclusions_and_separates_modes(self):
        with tempfile.TemporaryDirectory() as tmp, patch.object(sys, 'platform', 'darwin'), \
                patch.object(sys, 'stdout', io.StringIO()), patch.object(energy.screen, 'check_clock'), \
                patch.object(energy.screen, 'check_staging'), patch.object(energy, 'check_energy'), \
                patch.object(energy, 'battery'), patch.object(energy.work, 'setup_versions', return_value={'pi': 'one'}), \
                patch.object(energy, 'trial', return_value={'process_mw': .2, 'quiet_exclusion': 'background load'}) as run, \
                patch.object(energy, 'active_trial', return_value={'wait': {'process_mw': 3}, 'stream': {'process_mw': 4},
                                                                 'quiet_exclusion': None}) as active:
            (Path(tmp) / 'bin').mkdir()
            for mode, count in [('--battery', 2), ('--active', 1), ('', 1)]:
                path = Path(tmp) / (mode or 'idle')
                args = ([mode] if mode else []) + ['--rounds', '1', tmp, str(path), 'pi']
                energy.main(args)
                energy.main(args)
                rows = list(map(json.loads, path.read_text().splitlines()))
                self.assertEqual(len(rows), count)
                if mode != '--active':
                    self.assertEqual(rows[0]['quiet_exclusion'], 'background load')
                    with self.assertRaises(ValueError):
                        energy.main(['--active', tmp, str(path), 'pi'])
            self.assertEqual(run.call_count, 3)
            self.assertEqual(active.call_count, 1)

    @unittest.skipUnless(sys.platform == 'darwin', 'Mac libproc')
    def test_live_counter_advances(self):
        energy.check_energy()


if __name__ == '__main__':
    unittest.main()
