"""The rules of `preview` in package.json, checked with the real validator: python test/package-preview/test_preview.py

It writes only to a temporary folder and opens no address.
"""
import importlib.util
import json
import shutil
import tempfile
import unittest
from pathlib import Path

ROOT = Path(__file__).resolve().parents[2]
spec = importlib.util.spec_from_file_location("validate", ROOT / "skills/tool-creator/scripts/validate.py")
validator = importlib.util.module_from_spec(spec)
spec.loader.exec_module(validator)

IMAGE = {"url": "https://example.com/shots/one.webp", "alt": "A report with its sources"}
VIDEO = "https://www.youtube.com/watch?v=abcdefghijk"


class Preview(unittest.TestCase):
    def setUp(self):
        self.home = Path(tempfile.mkdtemp())
        self.addCleanup(shutil.rmtree, self.home, True)
        self.folder = self.home / "skills" / "git-assistant"
        shutil.copytree(ROOT / "skills/git-assistant", self.folder)

    def errors(self, *preview):
        """The errors about the preview; without an argument the package has none"""
        path = self.folder / "package.json"
        package = json.loads(path.read_text(encoding="utf-8"))
        package.pop("preview", None)
        if preview:
            package["preview"] = preview[0]
        path.write_text(json.dumps(package), encoding="utf-8")
        return validator.validate(self.folder)[0]

    def test_a_package_without_a_preview_stays_valid(self):
        self.assertEqual(self.errors(), [])

    def test_images_a_video_or_both(self):
        five = [{**IMAGE, "url": f"https://example.com/{n}.png"} for n in range(5)]
        for preview in ({"images": [IMAGE]}, {"video": VIDEO}, {"images": five, "video": VIDEO}):
            self.assertEqual(self.errors(preview), [], preview)

    def test_shapes_that_are_refused(self):
        six = [{**IMAGE, "url": f"https://example.com/{n}.png"} for n in range(6)]
        for preview in (None, [], {}, "x", {"images": []}, {"images": None}, {"images": six}, {"images": [IMAGE, IMAGE]}, {"images": [IMAGE["url"]]},
                        {"images": [{"url": IMAGE["url"]}]}, {"images": [{**IMAGE, "alt": " "}]}, {"images": [{**IMAGE, "alt": "x" * 161}]},
                        {"images": [{**IMAGE, "link": "https://example.com"}]}, {"video": [VIDEO]}, {"video": None}, {"videos": [VIDEO]}):
            self.assertTrue(self.errors(preview), preview)

    def test_image_addresses_that_are_refused(self):
        for url in ("http://example.com/a.png", "javascript:alert(1)//a.png", "data:image/png;base64,AAAA", "file:///C:/a.png", "//example.com/a.png", "a.png",
                    "https://example.com/a.png?user=1", "https://example.com/a.png#x", "https://example.com/pixel", "https://example.com/a.svg", "https://example.com/a.gif",
                    "https://me:pw@example.com/a.png", "https://example.com:8443/a.png", "https://localhost/a.png", "https://127.0.0.1/a.png", "https://192.168.1.1/a.png",
                    "https://[::1]/a.png", "https://router.local/a.png", "https://example.com/a b.png", "https://example.com\\a.png", ""):
            self.assertTrue(self.errors({"images": [{**IMAGE, "url": url}]}), url)

    def test_video_links(self):
        for link in (VIDEO, VIDEO + "&t=10s&list=PL1", "https://youtube.com/watch?app=desktop&v=abcdefghijk", "https://m.youtube.com/watch?v=abcdefghijk", "https://youtu.be/abcdefghijk?si=x",
                     "https://www.youtube.com/shorts/abcdefghijk", "https://www.youtube.com/embed/abcdefghijk", "https://www.youtube.com/live/abcdefghijk"):
            self.assertEqual(self.errors({"video": link}), [], link)
        for link in ("https://vimeo.com/123", "https://youtube.com.evil.example/watch?v=abcdefghijk", "https://evil.example/?u=youtube.com/watch?v=abcdefghijk", "http://youtu.be/abcdefghijk",
                     "https://www.youtube.com/@channel", "https://www.youtube.com/playlist?list=PL1", "https://youtu.be/short", "https://youtu.be/abcdefghijk/x", "javascript:alert(1)", "abcdefghijk", ""):
            self.assertTrue(self.errors({"video": link}), link)

    def test_pictures_in_the_package_exist_and_are_not_installed(self):
        own = {**IMAGE, "url": validator.REGISTRY_FILES + "skills/git-assistant/preview/one.webp"}
        self.assertIn("is not in the tool folder", " ".join(self.errors({"images": [own]})))
        (self.folder / "preview").mkdir()
        (self.folder / "preview/one.webp").write_bytes(b"x")
        self.assertEqual(self.errors({"images": [own]}), [])
        (self.folder / "preview/run.py").write_text("print(1)", encoding="utf-8")
        self.assertIn("preview/run.py", " ".join(self.errors({"images": [own]})), "only pictures are left out of the file list")


if __name__ == "__main__":
    unittest.main()
