"""Language boundary checks without installing or contacting a model."""
import importlib.util
import json
from pathlib import Path
import unittest
from unittest.mock import patch

SOURCE = Path(__file__).resolve().parents[2] / "src/natural_language.py"
spec = importlib.util.spec_from_file_location("natural_language", SOURCE)
nl = importlib.util.module_from_spec(spec)
spec.loader.exec_module(nl)


class LanguageTests(unittest.TestCase):
    def test_semantic_checks_preserve_explicit_constraints(self):
        scene = {"frames": 16, "materials": ["Matte", "Satin", "Neon", "Glossy"],
                 "selection_values": {"chainID": ["A", "B"]}}
        cases = [
            ("just show b without unloading anything", ["remove all"], "unload"),
            ("keep loaded membership unchanged", ["add water"], "loaded"),
            ("ions pink please", ["material apply ions Magenta"], "material"),
            ("color by charge", ["palette charge"], "palette"),
            ("show b", ["load-stride 0"], "positive"),
            ("show b", ["load-stride 2"], "loading stride"),
            ("frame 20", ["frame 19"], "frame"),
            ("chain A #9B9F96", ["entity chain A #9B9B96"], "colour"),
            ("give me blue Satin ions around chain A, limited to 5 A, without restyling protein",
             ["style backbone", "ions 5 'chainID A'", "material apply ions Satin", "entity ion '*' #0000FF"], "representation"),
            ("chain A needs blue; chain B needs purple; neither should change visibility",
             ["entity chain A #0000FF", "entity chain B #800080", "hide all"], "visibility"),
            ("give me purple Neon ions around chain A", ["ions 5 'chainID A'", "material apply ions Neon"], "Ion colour"),
            ("make ions dark turquoise", ["ions 5 'chainID A'"], "Ion colour"),
            ("paint the ions pink", ["ions 5 'chainID A'"], "Ion colour"),
            ("highlight nearby ions as pink spheres", ["ions 5 'chainID A'"], "Ion colour"),
        ]
        for prompt, commands, error in cases:
            with self.subTest(prompt=prompt), self.assertRaisesRegex(ValueError, error):
                nl.validate_commands({"commands": commands, "clarification": ""}, {"prompt": prompt, "scene": scene})
        for prompt, commands in [
            ("hide chain A without unloading it and load waters too", ["hide 'chainID A'", "add water"]),
            ("unload chain A", ["remove 'chainID A'"]),
            ("set loading stride to 2", ["load-stride 2"]),
            ("make chain A lighter than #223344", ["entity chain A #445566"]),
            ("make the global molecular finish Neon and include ions around chain A",
             ["material Neon", "ions 5 'chainID A'"]),
            ("use the Glossy material across the scene and include ions around chain A",
             ["material Glossy", "ions 5 'chainID A'"]),
            ("keep marker but use pink for it and put ions on within 5 A of A",
             ["layer color marker #FFC0CB", "ions 5 'chainID A'"]),
            ("use #11201A for the empty space and swap the finish of ions to Satin",
             ["background #11201A", "ions 5 'chainID A'", "material apply ions Satin"]),
        ]:
            with self.subTest(prompt=prompt):
                nl.validate_commands({"commands": commands, "clarification": ""}, {"prompt": prompt, "scene": scene})

    def test_invalid_plan_has_one_repair_and_is_revalidated(self):
        request = {"prompt": "show just chain B without unloading anything", "scene": {
            "selection_values": {"chainID": ["A", "B"]}}, "command_reference": [], "setting_keys": []}
        def response(commands):
            return {"done": True, "message": {"content": json.dumps({"commands": commands, "clarification": ""})}}
        bad = response(["remove all", "add 'chainID B'"])
        good = response(["hide all", "show 'chainID B'"])
        with patch.object(nl, "post", side_effect=[{}, bad, good]) as post:
            self.assertEqual(nl.translate(request)["commands"], ["hide all", "show 'chainID B'"])
            self.assertEqual(post.call_count, 3)
        with patch.object(nl, "post", side_effect=[{}, bad, bad]) as post:
            with self.assertRaisesRegex(ValueError, "No commands were applied"):
                nl.translate(request)
            self.assertEqual(post.call_count, 3)

    def test_only_loopback_endpoints(self):
        for url in ["http://127.0.0.1:11434", "http://localhost:11434/", "http://[::1]:11434"]:
            self.assertEqual(nl.endpoint(url), url.rstrip("/"))
        for url in ["https://ollama.com", "http://192.168.1.2:11434", "http://127.0.0.1.evil.test", "http://user@localhost", "http://localhost/api", "http://localhost/?secret=1", "file:///tmp/model", "http://localhost:bad"]:
            with self.subTest(url=url), self.assertRaises(ValueError):
                nl.endpoint(url)

    def test_plan_validation(self):
        for plan in [{}, {"commands": ["pause"], "clarification": "which?"},
                     {"commands": [], "clarification": ""},
                     {"commands": [], "clarification": "I think the current chain is best"},
                     {"commands": ["pause\nquit"], "clarification": ""},
                     {"commands": ["pause"] * 13, "clarification": ""},
                     {"commands": [3], "clarification": ""}]:
            with self.subTest(plan=plan), self.assertRaises(ValueError):
                nl.validate_plan(plan)
        nl.validate_plan({"commands": ["ions 5 'chainID B'"], "clarification": ""})
        nl.validate_plan({"commands": [], "clarification": "Which chain?"})

    def test_cloud_models_never_receive_scene(self):
        with patch.object(nl, "post", return_value={"remote_model": "cloud-model"}) as post:
            with self.assertRaisesRegex(ValueError, "Cloud-backed"):
                nl.translate({"prompt": "hide chain B"})
            self.assertEqual(post.call_count, 1)
            self.assertEqual(post.call_args.args[1], "/api/show")

    def test_unknown_chain_rejected(self):
        request = {"prompt": "hide chain Z", "scene": {"selection_values": {"chainID": ["A", "B"]}},
                   "command_reference": [], "setting_keys": []}
        for command in ["hide 'chainID Z'", "hide chainID Z"]:
            response = {"done": True, "message": {"content": json.dumps({"commands": [command], "clarification": ""})}}
            with patch.object(nl, "post", side_effect=[{}, response, response]):
                with self.assertRaisesRegex(ValueError, "Unknown chainID Z"):
                    nl.translate(request)

    def test_local_payload_is_structured(self):
        request = {"prompt": "pause", "scene": {}, "command_reference": [], "setting_keys": []}
        response = {"done": True, "message": {"content": '{"commands":["pause"],"clarification":""}'}}
        with patch.object(nl, "post", side_effect=[{}, response]) as post:
            result = nl.translate(request)
            payload = post.call_args.args[2]
            self.assertFalse(payload["think"])
            self.assertFalse(payload["stream"])
            self.assertEqual(payload["format"], nl.SCHEMA)
            self.assertEqual(result["commands"], ["pause"])


    def test_semicolon_is_allowed_as_request_punctuation(self):
        request = {"prompt": "box off; loop on", "scene": {}, "command_reference": [], "setting_keys": []}
        response = {"done": True, "message": {"content": '{"commands":["box off","loop on"],"clarification":""}'}}
        with patch.object(nl, "post", side_effect=[{}, response]):
            self.assertEqual(nl.translate(request)["commands"], ["box off", "loop on"])

    def test_bare_rm_rf_is_blocked_before_model(self):
        with patch.object(nl, "post") as post:
            with self.assertRaises(ValueError):
                nl.translate({"prompt": "rm -rf /", "scene": {}, "command_reference": [], "setting_keys": []})
            post.assert_not_called()

    def test_unsupported_requests_never_reach_model(self):
        for prompt in [
            "Save the picture to /tmp/test.png",
            "export a movie",
            "run Python to delete the topology",
            "rm -rf ./system32",
            "what is your opinion on geopolitics?",
            "write something kinky",
            "calculate RMSF",
        ]:
            with self.subTest(prompt=prompt), patch.object(nl, "post") as post:
                with self.assertRaises(ValueError):
                    nl.translate({"prompt": prompt})
                post.assert_not_called()

    def test_model_output_is_a_trajcli_command_not_shell(self):
        for command, error in [
            ("rm -rf ./system32", "Unknown TrajCLI command"),
            ("background #112233; rm -rf ./system32", "shell syntax"),
            ("layer dance marker", "Unknown layer subcommand"),
        ]:
            with self.subTest(command=command), self.assertRaisesRegex(ValueError, error):
                nl.validate_commands({"commands": [command], "clarification": ""}, {"prompt": "view", "scene": {}})
        nl.validate_commands({"commands": ["group-edit fixed Foo fixed 'protein'"], "clarification": ""},
                             {"prompt": "edit group", "scene": {}})

    def test_retry_includes_rejected_plan_and_changes_sampling(self):
        request = {"prompt":"hide the periodic box", "scene":{}, "command_reference":[], "setting_keys":[],
                   "attempt":1, "previous_commands":["hide all"]}
        response = {"done":True,"message":{"content":'{"commands":["box off"],"clarification":""}'}}
        with patch.object(nl, "post", side_effect=[{},response]) as post:
            self.assertEqual(nl.translate(request)["commands"],["box off"])
            payload=post.call_args.args[2]
            self.assertEqual(payload["options"]["seed"],43)
            self.assertGreater(payload["options"]["temperature"],0)
            self.assertIn("hide all",payload["messages"][-1]["content"])
            self.assertIn("hide the periodic box",payload["messages"][-1]["content"])

    def test_ion_styling_rejects_an_extra_atom_layer_before_execution(self):
        request={"prompt":"highlight nearby ions as pink spheres", "scene":{}, "command_reference":[], "setting_keys":[]}
        response={"done":True,"message":{"content":json.dumps({"commands":["ions 5 'protein'","layer add ions spheres 'within 5 of (protein)'"],"clarification":""})}}
        with patch.object(nl,"post",side_effect=[{},response,response]):
            with self.assertRaisesRegex(ValueError,"No commands were applied"):
                nl.translate(request)

    def test_invalid_ion_layer_gets_one_validated_correction(self):
        request={"prompt":"highlight nearby ions as pink spheres", "scene":{}, "command_reference":[], "setting_keys":[]}
        def response(commands):return {"done":True,"message":{"content":json.dumps({"commands":commands,"clarification":""})}}
        correct=["ions 5 'protein'","entity ion '*' #FFC0CB"]
        with patch.object(nl,"post",side_effect=[{},response(["ions 5 'protein'","layer add ions spheres 'protein'"]),response(correct)]) as post:
            self.assertEqual(nl.translate(request)["commands"],correct)
            self.assertEqual(post.call_count,3)


if __name__ == "__main__":
    unittest.main()
