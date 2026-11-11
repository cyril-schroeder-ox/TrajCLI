import contextlib
import importlib.machinery
import importlib.util
import io
import struct
import tempfile
import unittest
from pathlib import Path
from unittest.mock import patch

path = Path(__file__).resolve().parents[2] / "scripts/trajcli-md"
spec = importlib.util.spec_from_loader(
    "launcher", importlib.machinery.SourceFileLoader("launcher", str(path))
)
launcher = importlib.util.module_from_spec(spec)
spec.loader.exec_module(launcher)


class LauncherTests(unittest.TestCase):
    def test_managed_restart_releases_old_job_and_preserves_recovery_on_scheduler_failure(self):
        import os, json
        plan = self.plan()
        calls = []
        def run(command, env):
            calls.append(command)
            request = Path(env['TRAJCLI_RELAUNCH_FILE'])
            resume = request.parent/'resume.pvstate.json.gz'
            if len(calls) == 1:
                self.assertEqual(env['TRAJCLI_ALLOCATION_MIB'], '1024')
                resume.write_text(json.dumps(dict(version=1, source=dict(topology=str(self.tpr), trajectory=str(self.xtc)))))
                request.write_text(json.dumps(dict(version=1, memory_gib=3)))
                return 1  # Site srun may remap the task's special exit code.
            self.assertIn('--mem=3G', command)
            self.assertIn('--load-state', command)
            self.assertEqual(launcher.option_value(command, '--export-dir'), str(self.root/'chosen exports'))
            self.assertEqual(request.read_bytes(), b'')
            self.resume = resume
            return 1  # Scheduler refuses; never delete the saved state.
        with patch.dict(os.environ, {'XDG_STATE_HOME': str(self.root/'state')}, clear=True), patch.object(launcher.shutil, 'which', return_value='/usr/bin/srun'), patch.object(launcher.subprocess, 'call', side_effect=run):
            self.assertEqual(launcher.run_managed(plan, ['--export-dir', str(self.root/'chosen exports')], self.options, self.root), 1)
        self.assertEqual(len(calls), 2)
        self.assertTrue(self.resume.is_file())

    def test_normal_managed_exit_cleans_handoff_and_never_submits_another_job(self):
        import os
        with patch.dict(os.environ, {'XDG_STATE_HOME': str(self.root/'state')}, clear=True), patch.object(launcher.subprocess, 'call', return_value=0) as run:
            self.assertEqual(launcher.run_managed(self.plan(), [], self.options, self.root), 0)
        run.assert_called_once()
        self.assertFalse(list((self.root/'state/trajcli').iterdir()))

    def test_restart_request_cannot_supply_a_command_or_unbounded_memory(self):
        import os, json
        def run(command, env):
            request = Path(env['TRAJCLI_RELAUNCH_FILE'])
            (request.parent/'resume.pvstate.json.gz').touch()
            request.write_text(json.dumps(dict(version=1, memory_gib=2, command='untrusted')))
            return 75
        with patch.dict(os.environ, {'XDG_STATE_HOME': str(self.root/'state')}, clear=True), patch.object(launcher.subprocess, 'call', side_effect=run) as call:
            with self.assertRaises(ValueError):
                launcher.run_managed(self.plan(), [], self.options, self.root)
        call.assert_called_once()

    def test_local_login_run_can_request_a_new_allocation_only_after_confirmed_save(self):
        import os, json
        plan = self.plan(local=True)
        self.assertEqual(plan['mode'], 'local')
        calls = []
        def run(command, env):
            calls.append(command)
            if len(calls) == 1:
                self.assertNotIn('srun', command)
                self.assertNotIn('TRAJCLI_ALLOCATION_MIB', env)
                request = Path(env['TRAJCLI_RELAUNCH_FILE'])
                resume = request.parent/'resume.pvstate.json.gz'
                resume.write_text(json.dumps(dict(version=1, source=dict(topology=str(self.tpr), trajectory=str(self.xtc)))))
                request.write_text(json.dumps(dict(version=1, memory_gib=2)))
                return 75
            self.assertEqual(command[0], 'srun')
            self.assertIn('--mem=2G', command)
            self.assertIn('--load-state', command)
            return 0
        with patch.dict(os.environ, {'XDG_STATE_HOME': str(self.root/'state')}, clear=True), patch.object(launcher.shutil, 'which', return_value='/usr/bin/srun'), patch.object(launcher.subprocess, 'call', side_effect=run):
            self.assertTrue(launcher.can_supervise(plan, False))
            self.assertEqual(launcher.run_managed(plan, [], dict(self.options, local=True), self.root), 0)
        self.assertEqual(len(calls), 2)

    def test_local_supervision_never_enables_nested_allocations_or_headless_handoffs(self):
        with patch.object(launcher.shutil, 'which', return_value='/usr/bin/srun'):
            self.assertFalse(launcher.can_supervise({'mode':'local'}, False, {'SLURM_JOB_ID':'123'}))
            self.assertFalse(launcher.can_supervise({'mode':'existing-allocation'}, False, {}))
            self.assertFalse(launcher.can_supervise({'mode':'local'}, True, {}))
        with patch.object(launcher.shutil, 'which', return_value=None):
            self.assertFalse(launcher.can_supervise({'mode':'local'}, False, {}))

    def setUp(self):
        self.temp = tempfile.TemporaryDirectory(prefix="trajcli test ")
        self.root = Path(self.temp.name).resolve()
        self.tpr = self.root / "production.tpr"
        self.tpr.write_bytes(b"topology remains unparsed until compute allocation")
        self.xtc = self.root / "production.xtc"
        self.xtc.write_bytes(struct.pack(">iii", 1995, 80280, 0))
        self.options, _ = launcher.split_options([])

    def tearDown(self):
        self.temp.cleanup()

    def plan(self, args=None, env=None, **options):
        with patch.object(launcher.shutil, "which", return_value="/usr/bin/srun"):
            return launcher.make_plan(
                args or [str(self.xtc)],
                dict(self.options, **options),
                self.root,
                env or {},
            )

    def test_empty_launch_and_topology_only_and_load_stride(self):
        self.assertEqual(launcher.resolve_input([]), ([],None,None))
        with patch.object(launcher.shutil,"which",return_value=None):
            empty=launcher.make_plan([],dict(self.options,local=True),self.root,{})
        self.assertIsNone(empty["topology"])
        self.assertEqual(empty["atoms"], 0)
        self.assertFalse(empty["atoms_estimated"])
        message=launcher.launch_summary(empty, [])
        self.assertIn("empty viewer (no molecule loaded)", message)
        self.assertNotIn("100,000", message)
        self.assertIn("--render",empty["command"])
        static=self.plan([str(self.tpr)],local=True)
        self.assertIsNone(static["trajectory"])
        sampled=self.plan([str(self.tpr),str(self.xtc),"--load-stride","5"],local=True)
        self.assertEqual(launcher.option_value(sampled["command"],"--load-stride"),"5")

    def test_multiple_trajectories_natural_order_dedup_and_single_match_review(self):
        for number in (1,2,10):
            (self.root/f'traj{number}.xtc').write_bytes(self.xtc.read_bytes())
        pattern=str(self.root/'traj*.xtc')
        p=self.plan([str(self.tpr),pattern,str(self.root/'traj2.xtc')],local=True)
        self.assertEqual([Path(v).name for v in p['trajectories']],['traj1.xtc','traj2.xtc','traj10.xtc'])
        self.assertIn(pattern,p['command'])  # Binary reviews original patterns.
        self.assertFalse(p['atoms_estimated'])
        one=str(self.root/'traj?.xtc')
        self.assertIn(one,self.plan([str(self.tpr),one],local=True)['command'])
        (self.root/'traj2.xtc').write_bytes(struct.pack('>iii',1995,12,0))
        with self.assertRaises(ValueError):self.plan([str(self.tpr),pattern],local=True)

    def test_non_xtc_plan_defers_coordinate_validation_and_marks_sizing_estimate(self):
        trajectory=self.root/'run.dcd';trajectory.write_bytes(b'header left for the coordinate reader')
        p=self.plan([str(self.tpr),str(trajectory)],local=True)
        self.assertTrue(p['atoms_estimated'])
        self.assertEqual(p['trajectories'],[str(trajectory)])

    def test_trr_dcd_and_coordinate_export_use_headless_compute_step(self):
        for extension in ('trr','dcd'):
            path=self.root/('production.'+extension);path.write_bytes(b'coordinates parsed only on compute node')
            plan=self.plan([str(path),'--export-coordinates',str(self.root/'out.xtc'),'--export-range','1:10'])
            self.assertEqual(plan['topology'],str(self.tpr));self.assertEqual(plan['trajectory'],str(path))
            self.assertNotIn('--pty',plan['command']);self.assertIn('--export-coordinates',plan['command'])

    def test_backup_reopens_latest_source_pair_without_a_load_state_conflict(self):
        import gzip, json, os
        folder=self.root/"state/trajcli";folder.mkdir(parents=True)
        (folder/"latest-session.pvstate.json.gz").write_bytes(gzip.compress(json.dumps(dict(version=1,source=dict(topology=str(self.tpr),trajectory=str(self.xtc)))).encode()))
        with patch.dict(os.environ,{"XDG_STATE_HOME":str(folder.parent)}):
            plan=self.plan(["--backup"],local=True)
        self.assertEqual(plan["topology"],str(self.tpr))
        self.assertEqual(plan["trajectory"],str(self.xtc))
        self.assertIn("--backup",plan["command"])
        self.assertNotIn("--load-state",plan["command"])

    def test_fetch_plan_defers_network_until_execution_and_labels_atom_estimate(self):
        plan=self.plan(["--fetch","P69905"],local=True)
        self.assertIsNone(plan["topology"])
        self.assertTrue(plan["atoms_estimated"])
        self.assertIn("resource estimate", launcher.launch_summary(plan, ["--fetch", "P69905"]))
        self.assertIn("P69905",plan["command"])
        self.assertIn("braille",plan["command"])

    def test_xtc_and_directory_find_matching_topology(self):
        for value in (self.xtc, self.root):
            p = self.plan([str(value)])
            self.assertEqual(p["topology"], str(self.tpr))
            self.assertEqual(p["trajectory"], str(self.xtc))
            self.assertEqual(p["atoms"], 80280)
            self.assertEqual((p["cpus"], p["memory"]), (2, "1G"))
            self.assertEqual(p["command"][0], "srun")

    def test_static_topology_does_not_autoload_neighbor_trajectory(self):
        for suffix in (".tpr", ".pdb"):
            top = self.root / ("production" + suffix)
            top.touch()
            plan = self.plan([str(top)])
            self.assertIsNone(plan["trajectory"])
            self.assertEqual(
                plan["command"][plan["command"].index("--render") + 1], "braille"
            )

    def test_launcher_defaults_to_braille_and_preserves_explicit_renderers(self):
        for local in (False, True):
            command = self.plan(local=local)["command"]
            self.assertEqual(launcher.option_value(command, "--render"), "braille")
            for flags in (["--render", "ascii"], ["--render=blocks"], ["--hd"], ["--fullhd"]):
                command = self.plan([str(self.xtc), *flags], local=local)["command"]
                self.assertNotIn("braille", command)
                for flag in flags:
                    self.assertIn(flag, command)

    def test_explicit_topology_trajectory_pair(self):
        for suffix in (".tpr", ".pdb"):
            top = self.root / ("topology" + suffix)
            top.touch()
            for tail in ([str(self.xtc)], ["--trajectory", str(self.xtc)]):
                p = self.plan([str(top)] + tail)
                self.assertEqual(p["topology"], str(top))
                self.assertEqual(p["trajectory"], str(self.xtc))
                self.assertEqual(p["command"].count("--trajectory"), 1)

    def test_saved_state_references_are_relative_to_state_file_not_working_directory(self):
        import json
        folder = self.root / "views"
        folder.mkdir()
        path = folder / "site.pvstate.json"
        path.write_text(json.dumps(dict(version=1, source=dict(topology="../production.tpr", trajectory="../production.xtc"))))
        p = self.plan(["--load-state", str(path)], local=True)
        self.assertEqual(Path(p["topology"]).resolve(), self.tpr)
        self.assertEqual(Path(p["trajectory"]).resolve(), self.xtc)
        self.assertIn("--load-state", p["command"])
        self.assertIn(str(path), p["command"])

    def test_gzip_state_detected_by_contents_and_rejects_corrupt_stream(self):
        import gzip, json
        path = self.root / "state-without-extension"
        data = json.dumps(dict(version=1, source=dict(topology=str(self.tpr), trajectory=str(self.xtc)))).encode()
        path.write_bytes(gzip.compress(data))
        self.assertEqual(self.plan(["--load-state", str(path)], local=True)["topology"], str(self.tpr))
        path.write_bytes(gzip.compress(data)[:-5])
        with self.assertRaises((EOFError, OSError)):
            self.plan(["--load-state", str(path)], local=True)

    def test_directory_prefers_unique_matching_pair_over_processed_trajectories(self):
        (self.root / "processed.xtc").write_bytes(self.xtc.read_bytes())
        self.assertEqual(self.plan([str(self.root)])["trajectory"], str(self.xtc))

    def test_production_pair_is_preferred_over_equilibration_pair(self):
        (self.root / "equilibration.xtc").write_bytes(self.xtc.read_bytes())
        (self.root / "equilibration.tpr").write_bytes(b"topology")
        self.assertEqual(self.plan([str(self.root)])["trajectory"], str(self.xtc))

    def test_file_size_does_not_set_streaming_ram(self):
        a = self.plan()
        with self.xtc.open("ab") as handle:
            handle.truncate(300 * 1024**2)
        b = self.plan()
        self.assertEqual(a["memory"], b["memory"])
        self.assertGreater(b["trajectory_bytes"], a["trajectory_bytes"])

    def test_existing_compute_step_does_not_nest_srun(self):
        p = self.plan(
            env={
                "SLURM_JOB_ID": "123",
                "SLURM_STEP_ID": "0",
                "SLURM_CPUS_PER_TASK": "1",
            }
        )
        self.assertEqual(p["mode"], "existing-allocation")
        self.assertNotIn("srun", p["command"])
        self.assertEqual(p["cpus"], 1)
        self.assertEqual(p["command"][-2:], ["--threads", "1"])

    def test_salloc_shell_enters_existing_job_instead_of_running_on_login(self):
        p = self.plan(env={"SLURM_JOB_ID": "123", "SLURM_CPUS_PER_TASK": "2"})
        self.assertEqual(p["mode"], "existing-allocation-step")
        self.assertIn("--jobid=123", p["command"])
        self.assertFalse(any(x.startswith("--partition") for x in p["command"]))

    def test_local_bypasses_scheduler_and_respects_existing_cpu_limit(self):
        p = self.plan(
            env={"SLURM_JOB_ID": "123", "SLURM_CPUS_PER_TASK": "1"},
            local=True,
            cpus="4",
        )
        self.assertEqual(p["mode"], "local")
        self.assertNotIn("srun", p["command"])
        self.assertEqual(p["command"][-2:], ["--threads", "1"])

    def test_local_respects_cpu_affinity(self):
        with patch.object(
            launcher.os, "sched_getaffinity", return_value={0}, create=True
        ):
            p = self.plan(local=True, cpus="4")
        self.assertEqual(p["cpus"], 1)
        self.assertNotIn("srun", p["command"])

    def test_local_execution_does_not_query_or_start_scheduler(self):
        with (
            patch.object(launcher.os, "environ", {"XDG_STATE_HOME": str(self.root/"state")}),
            patch.object(launcher.shutil, "which", return_value="/usr/bin/srun"),
            patch.object(launcher.subprocess, "call", return_value=0) as execute,
            patch.object(launcher.subprocess, "run") as scheduler,
        ):
            with self.assertRaises(SystemExit) as stopped:
                launcher.main([str(self.xtc), "--local"])
            self.assertEqual(stopped.exception.code, 0)
        scheduler.assert_not_called()
        self.assertEqual(
            execute.call_args.args[0][0], str(path.parent.parent / "bin/trajcli")
        )
        self.assertNotIn("srun", execute.call_args.args[0])

    def test_explicit_resources_and_selection_remain_argument_arrays(self):
        p = self.plan(
            [str(self.xtc), "--select", "protein or resname ATP", "--threads", "3"],
            cpus="4",
            mem="3G",
            time="00:20:00",
        )
        self.assertEqual(p["cpus"], 4)
        self.assertIn("--mem=3G", p["command"])
        self.assertIn("protein or resname ATP", p["command"])
        self.assertEqual(p["command"][-2:], ["--threads", "4"])

    def test_large_system_gets_more_cpu_and_memory(self):
        self.xtc.write_bytes(struct.pack(">iii", 1995, 1000000, 0))
        p = self.plan()
        self.assertEqual(p["cpus"], 4)
        self.assertGreater(int(p["memory"][:-1]), 1)

    def test_ambiguity_and_invalid_headers_fail_before_scheduling(self):
        (self.root / "other.xtc").write_bytes(self.xtc.read_bytes())
        (self.root / "other.tpr").write_bytes(b"another valid pair")
        self.xtc.rename(self.root / "run_a.xtc")
        self.tpr.rename(self.root / "run_a.tpr")
        with self.assertRaises(ValueError):
            self.plan([str(self.root)])
        self.tpr.write_bytes(b"topology")
        self.xtc.write_bytes(b"not an xtc!!")
        with self.assertRaises(ValueError):
            self.plan()

    def test_interactive_pty_and_headless_execution(self):
        with (
            patch.object(launcher.sys.stdin, "isatty", return_value=True),
            patch.object(launcher.sys.stdout, "isatty", return_value=True),
        ):
            self.assertIn("--pty", self.plan()["command"])
            self.assertNotIn(
                "--pty", self.plan([str(self.xtc), "--snapshot=frame.png"])["command"]
            )

    def test_plan_never_executes_or_queries_scheduler(self):
        output = io.StringIO()
        with (
            patch.object(launcher.shutil, "which", return_value="/usr/bin/srun"),
            patch.object(launcher.os, "execvp") as execute,
            patch.object(launcher.subprocess, "run") as scheduler,
            contextlib.redirect_stdout(output),
        ):
            launcher.main([str(self.xtc), "--plan"])
            execute.assert_not_called()
            scheduler.assert_not_called()
        self.assertIn("80280", output.getvalue())

    def test_invalid_resource_override_fails(self):
        for options in ({"cpus": "0"}, {"mem": "-1G"}, {"time": "tomorrow"}):
            with self.assertRaises(ValueError):
                self.plan(**options)


if __name__ == "__main__":
    unittest.main(verbosity=2)
