"""Data-only profile checks; no model download or GPU use."""
import json
from pathlib import Path, PurePosixPath
import unittest

ROOT = Path(__file__).resolve().parents[1]
MANIFEST = json.loads((ROOT / "models/h3-profiles.json").read_text(encoding="utf-8"))


class ProfileTests(unittest.TestCase):
    def test_exact_source_identity_and_safe_destinations(self):
        models = MANIFEST["models"]
        self.assertEqual(len({m["id"] for m in models}), len(models))
        for model in models:
            self.assertRegex(model["revision"], r"^[a-f0-9]{40}$")
            self.assertRegex(model["sha256"], r"^[a-f0-9]{64}$")
            self.assertGreater(model["bytes"], 0)
            self.assertIn(model["repo"], {"VideoRebirthAI/hyperflow-h3-flash", "Comfy-Org/MiniMax-H3"})
            self.assertIn(model["directory"], {"diffusion_models", "text_encoders", "vae"})
            path = PurePosixPath(model["path"])
            self.assertFalse(path.is_absolute())
            self.assertNotIn("..", path.parts)
            self.assertIn(path.suffix, {".gguf", ".safetensors"})

    def test_minimal_profiles_share_only_companions(self):
        models = {m["id"]: m for m in MANIFEST["models"]}
        profiles = MANIFEST["profiles"]
        self.assertEqual(len(profiles), 2)
        for profile in profiles:
            ids = profile["files"]
            self.assertEqual(len(set(ids)), 4)
            self.assertEqual(sum(models[i]["bytes"] for i in ids), profile["weightBytes"])
            self.assertEqual(profile["pipelines"], ["t2v", "i2v"])
            self.assertEqual(profile["status"], "unverified")
        self.assertEqual(set(profiles[0]["files"]) & set(profiles[1]["files"]), {"encoder", "video-vae", "audio-vae"})
        self.assertTrue(MANIFEST["license"]["requiresExplicitAcceptance"])


if __name__ == "__main__":
    unittest.main()
