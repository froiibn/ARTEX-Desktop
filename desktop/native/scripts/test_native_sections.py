"""Release evidence must track the source inventory, not a stale screen count."""
from pathlib import Path
import tempfile
import unittest
from native_sections import source_sections


class NativeSectionTests(unittest.TestCase):
    def test_current_source_includes_target_screen_and_unique_labels(self):
        labels = source_sections(Path(__file__).resolve().parents[3])
        self.assertIn("분석 대상", labels)
        self.assertEqual(len(labels), len(set(labels)))

    def test_missing_duplicate_and_declared_count_mismatch_are_rejected(self):
        template = """pub const ALL: [Self; COUNT] = [Self::A, Self::B,];
    pub fn label(self) -> &'static str {
        match self { Self::A => "Alpha", Self::B => "Beta", }
    }
    pub fn collection"""
        with tempfile.TemporaryDirectory() as directory:
            repo=Path(directory); p=repo/"desktop/native/src/model.rs"
            p.parent.mkdir(parents=True)
            p.write_text(template.replace("COUNT","2"),encoding="utf-8")
            self.assertEqual(source_sections(repo),["Alpha","Beta"])
            for text in [template.replace("COUNT","3"),
                         template.replace("COUNT","2").replace('Self::B => "Beta",',''),
                         template.replace("COUNT","2").replace('"Beta"','"Alpha"')]:
                p.write_text(text,encoding="utf-8")
                with self.assertRaises(ValueError): source_sections(repo)
