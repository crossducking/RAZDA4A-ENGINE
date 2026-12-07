"""Synthetic route116 evidence; exercise the real audit_walks metric functions."""
import copy
import csv
from datetime import datetime, timedelta
import json
from pathlib import Path
import tempfile
import unittest
from unittest.mock import patch
import compare_uploads as c

class ComparisonTests(unittest.TestCase):

    def setUp(self):
        temp = tempfile.TemporaryDirectory()
        self.addCleanup(temp.cleanup)
        self.root = Path(temp.name)
        self.manifest = {'builds': {kind: {'revision': ch * 40, 'exe_sha256': ch * 64,
                    'build_sha256': other * 64} for kind, ch, other in (('control', 'a', 'c'), (
                        'candidate', 'b', 'd'))}, 'pairs': []}
        for name, value in (('CONTROL_BUILD', {k: v for k, v in self.manifest['builds']['control'
                    ].items() if k in ('revision', 'exe_sha256')}), ('CANDIDATE_REVISION',
                self.manifest['builds']['candidate']['revision'])):
            pin = patch.object(c, name, value)
            pin.start()
            self.addCleanup(pin.stop)
        for kinds, seconds in ((('control', 'control'), (0, 200)), (('control', 'candidate'), (400,
                    600)), (('candidate', 'control'), (800, 1000))):
            pair = []
            for kind, second in zip(kinds, seconds):
                path = self.root / f'run-{second}'
                self.write_arm(path, kind, second)
                pair.insert(0, {'path': path.name, 'type': kind, 'input_digest': '0' * 64})
            self.manifest['pairs'].append(pair)
        patcher = patch.object(c, 'SAVE_SHA', c.sha(self.root / 'run-0' / 'save-input.json'))
        patcher.start()
        self.addCleanup(patcher.stop)
        for arm in self.arms():
            self.edit(arm, 'preparation.json', {'qa_inventory_sha256': c.SAVE_SHA})
        self.pin()

    def arms(self):
        return [self.root / spec['path'] for pair in self.manifest['pairs'] for spec in pair]

    def write_json(self, path, value):
        path.write_text(json.dumps(value), encoding='utf-8')

    def write_csv(self, path, records):
        with path.open('w', newline='') as stream:
            writer = csv.DictWriter(stream, fieldnames=list(records[0]))
            writer.writeheader()
            writer.writerows(records)

    def edit(self, arm, file, updates, relink=True):
        obj = c.walks.read_json(arm / file)
        obj.update(updates)
        self.write_json(arm / file, obj)
        if relink:
            prep = c.walks.read_json(arm / 'preparation.json')
            prep['env_sha256'] = c.sha(arm / 'env.json')
            self.write_json(arm / 'preparation.json', prep)
            qual = c.walks.read_json(arm / 'qualification.json')
            qual.update(preparation_sha256=c.sha(arm / 'preparation.json'), env_sha256=prep[
                    'env_sha256'])
            self.write_json(arm / 'qualification.json', qual)
            result = c.walks.read_json(arm / 'result.json')
            result['env_sha256'] = prep['env_sha256']
            self.write_json(arm / 'result.json', result)

    def write_arm(self, path, kind, second):
        path.mkdir()
        build = self.manifest['builds'][kind]
        start = datetime(2026, 12, 6) + timedelta(seconds=second)
        utc = lambda s: (start + timedelta(seconds=s)).isoformat() + 'Z'
        offset = 1 + second / 1000
        run = 'C:\\isolated\\' + path.name
        env = {'VICTORY_' + k: v for k, v in c.PROFILE.items()}
        env.update({'VICTORY_' + k: run + '\\' + v for k, v in c.BINDINGS.items()})
        env['VICTORY_LOG'] = 'gpu=info,host=warn'
        self.write_json(path / 'env.json', env)
        self.write_json(path / 'save-input.json', [{'path': 'synthetic/save', 'sha256': 'f' * 64}])
        prep = dict(status='prepared', error=None, run=run, capture='Control', capture_at_s=[],
            thin_threads=5, frames_per_capture=12, source_revision=build['revision'],
            exe_sha256=build['exe_sha256'], build_sha256=build['build_sha256'],
            qa_manifest_sha256=c.QA_SHA, qa_inventory_sha256=c.SAVE_SHA, env_file='env.json',
            env_sha256=c.sha(path / 'env.json'), books=c.BOOKS, warm_fingerprint=c.FINGERPRINT,
            quarantine=c.QUARANTINE, library={'sha256': c.LIBRARY_SHA, 'length': 554212,
                'path': 'synthetic library', 'producer': 'synthetic source'})
        self.write_json(path / 'preparation.json', prep)
        warm = [
            f'88865 pipelines known, 5048 made before ({c.FINGERPRINT}), 1 bad; 0 to make, 1 processes',
            '0 made in 1 s (0 have no host pipeline, 0 ended their process); ms each: median 0.0']
        self.write_json(path / 'qualification.json', dict(status='qualified',
                preparation_sha256=c.sha(path / 'preparation.json'), env_sha256=prep['env_sha256'],
                exe_sha256=build['exe_sha256'], fingerprint=c.FINGERPRINT, ready=5048,
                quarantined=c.QUARANTINE, probe=warm, control=warm))
        accepted = utc(-1) + ' INFO host pipeline library loaded bytes=554212'
        result = dict(status='complete', exit_code=0, reason=None, close_requested=True,
            pid=100 + second, revision=build['revision'], exe_sha256=build['exe_sha256'],
            env_file='env.json', env_sha256=prep['env_sha256'], capture='Control', started=utc(-2),
            creation_utc=utc(-2),
            command_line='"D:\\build\\victory.exe" run "C:\\game.exe" --console series-s --execute',
            agility_path='D:\\build\\D3D12\\D3D12Core.dll', accepted_library=accepted, route=dict(
                t0_utc=utc(0), walk_utc=utc(60.75), end_utc=utc(116), pacing_at_t0_s=offset,
                elapsed_s=116.0), timeline=dict(requested=[], written=[], missing=[],
                written_count=0, no_trace=True, markers=[]))
        self.write_json(path / 'result.json', result)
        self.write_csv(path / 'route116.csv', [dict(event=e, planned_s=s, elapsed_s=s, utc=utc(s),
                    pid=result['pid'], foreground=1, key=k, down=d, pacing_s=f'{offset + s:.3f}')
                for e, s, k, d in c.ROUTE])
        frames = []
        signals = []
        rate = 2 if kind == 'candidate' else 1
        for i in range(1171):
            t = f'{offset + i / 10:.3f}'
            frames.append(dict(elapsed_s=t, dt_ms=100, draws=50))
            signals.append(dict(frame=i, t_s=t, draws=50, presented=1, mesh_recorded=1, sub_calls=2,
                    pso_live_n=0, dropped_total=i // 100, tex_uploads_total=i * rate,
                    tex_upload_bytes_total=i * rate * 1024, tex_full_total=i // 10,
                    tex_due=10 if kind == 'candidate' else 20))
        self.write_csv(path / 'pacing.csv', frames)
        self.write_csv(path / 'route-gate.csv', signals)
        (path / 'runtime.log').write_text(accepted + '\n' + ''.join((utc(s
                    ) + ' INFO gpu memory heartbeat free_mb=100 private_mb=200\n' for s in (61, 70,
                        80, 90, 100, 114))))

    def pin(self):
        for pair in self.manifest['pairs']:
            for spec in pair:
                spec['input_digest'] = c.digest_arm(self.root / spec['path'])

    def run_compare(self):
        self.pin()
        return c.compare(self.root, self.manifest)

    def reject(self, reason):
        with self.assertRaisesRegex(ValueError, reason):
            self.run_compare()

    def test_complete_comparison_and_same_order_full_window_metrics(self):
        report = self.run_compare()
        self.assertEqual(report['window_s'], [60.75, 115.0])
        self.assertEqual(report['pairs'][1]['execution_order'], ['control', 'candidate'])
        self.assertEqual(report['pairs'][2]['execution_order'], ['candidate', 'control'])
        for rank in ('1', '2'):
            diff = report['same_order_differences'][rank]['candidate_minus_control']
            self.assertEqual(diff['textures.delta.tex_upload_bytes_total'], 542 * 1024)
            self.assertEqual(diff['textures.dropped_total_delta'], 0)
            self.assertEqual(diff['textures.tex_due.max'], -10)
            self.assertEqual(diff['memory.private_max'], 0)
        self.assertNotIn(str(self.root), json.dumps(report))
        self.assertNotIn('C:\\', json.dumps(report))

    def test_pinned_input_digest(self):
        (self.arms()[0] / 'runtime.log').write_text('changed')
        with self.assertRaisesRegex(ValueError, 'pinned input digest'):
            c.compare(self.root, self.manifest)

    def test_missing_save_inventory(self):
        (self.arms()[0] / 'save-input.json').unlink()
        with self.assertRaises(OSError):
            c.compare(self.root, self.manifest)

    def test_mixed_route120(self):
        (self.arms()[0] / 'route120.csv').write_text('historical')
        self.reject('mixed route')

    def test_pair_result_format(self):
        self.write_json(self.root / 'pair-result.json', {'status': 'complete'})
        self.reject('mixed route')

    def test_old_manifest_shape(self):
        self.manifest['pairs'][0] = {'path': 'old-pair', 'A': {}, 'B': {}}
        with self.assertRaisesRegex(ValueError, 'pair needs two'):
            c.compare(self.root, self.manifest)

    def test_refused_run(self):
        self.edit(self.arms()[0], 'result.json', {'status': 'invalid', 'reason': 'refused'})
        self.reject('incomplete or refused')

    def test_stale_qualification(self):
        self.edit(self.arms()[0], 'preparation.json', {'estimated_seed_bytes': 123}, relink=False)
        self.reject('stale qualification')

    def test_stale_env(self):
        self.edit(self.arms()[0], 'env.json', {'EXTRA': 'changed'}, relink=False)
        self.reject('stale qualification')

    def test_wrong_pinned_build_manifest(self):
        self.edit(self.arms()[0], 'preparation.json', {'build_sha256': 'e' * 64})
        self.reject('unexpected build identity')

    def test_old_source_revision_field(self):
        p = self.arms()[0] / 'result.json'
        obj = c.walks.read_json(p)
        obj['source_revision'] = obj.pop('revision')
        self.write_json(p, obj)
        self.pin()
        with self.assertRaises(KeyError):
            c.compare(self.root, self.manifest)

    def test_stale_save_source(self):
        self.edit(self.arms()[0], 'preparation.json', {'qa_manifest_sha256': 'e' * 64})
        self.reject('different save source')

    def test_save_inventory_substitution(self):
        (self.arms()[0] / 'save-input.json').write_text('[]')
        self.reject('different save source')

    def test_different_warm_book(self):
        books = dict(c.BOOKS)
        books['warm-done.txt'] = 'e' * 64
        self.edit(self.arms()[0], 'preparation.json', {'books': books})
        self.reject('different warm inputs')

    def test_stale_warm_evidence(self):
        self.edit(self.arms()[0], 'qualification.json', {'probe': ['old qualification', 'did work']}
            )
        self.reject('warm qualification')

    def test_agility_substitution(self):
        self.edit(self.arms()[0], 'result.json', {'agility_sha256': 'e' * 64})
        self.reject('stale build provenance')

    def test_agility_binding(self):
        self.edit(self.arms()[0], 'result.json', {'agility_path': 'C:\\other\\D3D12Core.dll'})
        self.reject('Agility binding')

    def test_optional_build_manifest_checked(self):
        self.write_json(self.arms()[0] / 'build-result.json', {'status': 'invalid'})
        self.reject('optional build manifest')

    def test_timeline(self):
        self.edit(self.arms()[0], 'env.json', {'VICTORY_TIMELINE': '0'})
        self.reject('trace, timeline')

    def test_trace_file(self):
        (self.arms()[0] / 'trace-capture.json').write_text('{}')
        self.reject('trace/timeline')

    def test_frame_generation(self):
        self.edit(self.arms()[0], 'env.json', {'VICTORY_FIDELITYFX_FRAMEGEN': '1'})
        self.reject('non-RAW350')

    def test_different_candidate_setting(self):
        self.edit(self.root / 'run-800', 'env.json', {'VICTORY_EXTRA': '1'})
        self.reject('different environment')

    def test_duplicate_path(self):
        self.manifest['pairs'][0][1] = copy.deepcopy(self.manifest['pairs'][0][0])
        self.reject('duplicate run directory')

    def test_duplicate_raw(self):
        (self.root / 'run-200' / 'pacing.csv').write_bytes((self.root / 'run-0' / 'pacing.csv'
            ).read_bytes())
        self.reject('duplicate raw recording')

    def test_file_symlink_escape(self):
        with tempfile.TemporaryDirectory() as external:
            file = Path(external) / 'result.json'
            file.write_text('{}')
            target = self.arms()[0] / 'result.json'
            target.unlink()
            target.symlink_to(file)
            self.reject('escapes archive')

    def test_counter_reset_inside_full_window(self):
        p = self.arms()[0] / 'route-gate.csv'
        rows = list(c.walks.rows(p))
        rows[800]['dropped_total'] = '0'
        self.write_csv(p, rows)
        self.reject('counter reset')

    def test_incomplete_stream(self):
        p = self.arms()[0] / 'pacing.csv'
        rows = list(c.walks.rows(p))
        self.write_csv(p, rows[:1000])
        self.reject('ends before')

    def test_route_timing_shift(self):
        p = self.arms()[0] / 'route116.csv'
        rows = list(c.walks.rows(p))
        rows[4]['elapsed_s'] = '61'
        self.write_csv(p, rows)
        self.reject('timing disagreement')

    def test_stale_result_route(self):
        p = self.arms()[0] / 'result.json'
        obj = c.walks.read_json(p)
        obj['route']['elapsed_s'] = 120
        self.write_json(p, obj)
        self.reject('clock disagreement')

    def test_no_memory(self):
        p = self.arms()[0] / 'runtime.log'
        p.write_text(p.read_text().splitlines()[0] + '\n')
        self.reject('no memory samples')

    def test_runtime_timeline_activity(self):
        p = self.arms()[0] / 'runtime.log'
        p.write_text(p.read_text() + 'victory_gpu::timeline::record: captured\n')
        self.reject('runtime refusal')

    def test_missing_counterbalanced_pair(self):
        self.manifest['pairs'][2][0]['type'] = 'candidate'
        build = self.manifest['builds']['candidate']
        arm = self.root / 'run-1000'
        self.edit(arm, 'result.json', {'revision': build['revision'], 'exe_sha256': build[
                    'exe_sha256']})
        self.edit(arm, 'preparation.json', {'source_revision': build['revision'],
                'exe_sha256': build['exe_sha256'], 'build_sha256': build['build_sha256']})
        self.edit(arm, 'qualification.json', {'exe_sha256': build['exe_sha256']})
        self.reject('missing control/control')

    def test_parent_traversal(self):
        self.manifest['pairs'][0][0]['path'] = '../escape'
        with self.assertRaisesRegex(ValueError, 'without traversal'):
            c.compare(self.root, self.manifest)

    def test_aa_only_accepts_no_candidate_fields(self):
        manifest = {'builds': {'control': self.manifest['builds']['control']},
            'pairs': self.manifest['pairs'][:1]}
        report = c.compare(self.root, manifest, aa_only=True)
        self.assertEqual(report['mode'], 'aa-only')
        self.assertEqual(report['same_order_differences'], {})
        self.assertEqual(report['pairs'][0]['arms'][0]['metrics']['max_ms'], 100)
        self.assertEqual(report['pairs'][0]['arms'][0]['metrics']['one_percent_low_fps'], 10)

    def test_aa_only_rejects_candidate_fields(self):
        with self.assertRaisesRegex(ValueError, 'unexpected manifest fields'):
            c.compare(self.root, self.manifest, aa_only=True)

    def test_aa_only_rejects_refusal(self):
        self.edit(self.root / 'run-0', 'result.json', {'status': 'invalid'})
        self.pin()
        manifest = {'builds': {'control': self.manifest['builds']['control']},
            'pairs': self.manifest['pairs'][:1]}
        with self.assertRaisesRegex(ValueError, 'incomplete or refused'):
            c.compare(self.root, manifest, aa_only=True)

    def test_aa_only_requires_two_completed_controls(self):
        manifest = {'builds': {'control': self.manifest['builds']['control']}, 'pairs': [
                self.manifest['pairs'][0][:1]]}
        with self.assertRaisesRegex(ValueError, 'pair needs two'):
            c.compare(self.root, manifest, aa_only=True)

    def test_log_override_not_hidden_by_sorting(self):
        self.edit(self.arms()[0], 'env.json', {'VICTORY_LOG': 'host=warn,host=debug'})
        self.reject('ambiguous or duplicate')

    def test_log_directive_order_is_irrelevant_without_overrides(self):
        self.edit(self.arms()[0], 'env.json', {'VICTORY_LOG': 'host=warn,gpu=info'})
        self.run_compare()

    def test_empty_scene(self):
        arm = self.arms()[0]
        for file in ('pacing.csv', 'route-gate.csv'):
            rows = list(c.walks.rows(arm / file))
            for row in rows:
                row['draws'] = '0'
                if 'mesh_recorded' in row:
                    row['mesh_recorded'] = '0'
            self.write_csv(arm / file, rows)
        self.reject('zero scene work')

    def test_empty_tail(self):
        arm = self.arms()[0]
        offset = c.walks.read_json(arm / 'result.json')['route']['pacing_at_t0_s']
        for file, field in (('pacing.csv', 'elapsed_s'), ('route-gate.csv', 't_s')):
            rows = list(c.walks.rows(arm / file))
            for row in rows:
                if 110 <= float(row[field]) - offset < 115:
                    row['draws'] = '0'
                    if 'mesh_recorded' in row:
                        row['mesh_recorded'] = '0'
            self.write_csv(arm / file, rows)
        self.reject('empty tail')

    def test_source_tolerance_250ms(self):
        arm = self.arms()[0]
        route = list(c.walks.rows(arm / 'route116.csv'))
        for i in (1, 2):
            row = route[i]
            row['elapsed_s'] = str(float(row['elapsed_s']) + 0.2)
            row['pacing_s'] = str(float(row['pacing_s']) + 0.2)
            row['utc'] = (c.walks.utc(row['utc']) + timedelta(seconds=0.2)).isoformat() + 'Z'
        self.write_csv(arm / 'route116.csv', route)
        self.run_compare()

    def test_one_percent_low_uses_mean_worst_ceil_count(self):
        frames = [{'dt_ms': ms, 'draws': 1} for ms in [10] * 99 + [100, 200]]
        self.assertAlmostEqual(c.frame_metrics(frames)['one_percent_low_fps'], 1000 / 150)
        self.assertEqual(c.frame_metrics(frames)['max_ms'], 200)
        report = self.run_compare()
        metric = report['pairs'][0]['arms'][0]['metrics']
        self.assertEqual(metric['n'], 542)
        self.assertEqual(metric['one_percent_low_fps'], 10)
        self.assertEqual(metric['draws_total'], 542 * 50)
        self.assertEqual(metric['mesh_frames'], 542)

    def test_optional_candidate_build_schema(self):
        build = self.manifest['builds']['candidate']
        actual = dict(status='completed', revision=build['revision'], exit_code=0, profile='diag',
            diagnostics=True, target='x86_64-pc-windows-msvc', lto=False, codegen_units=16,
            agility_runtime=True, agility_version='1.620.2', agility_export_version=620, hashes={
                'victory.exe': build['exe_sha256'], 'D3D12\\D3D12Core.dll': c.AGILITY_SHA})
        for arm in (self.root / 'run-600', self.root / 'run-800'):
            self.write_json(arm / 'build-result.json', actual)
            self.edit(arm, 'preparation.json', {'build_sha256': c.sha(arm / 'build-result.json')})
        build['build_sha256'] = c.sha(self.root / 'run-600' / 'build-result.json')
        self.run_compare()
if __name__ == '__main__':
    unittest.main()
