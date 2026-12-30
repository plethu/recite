"""Only a maintainer decision on this head covers a migration or a CI policy edit."""

import json
import subprocess
import sys
import unittest
from pathlib import Path
from unittest.mock import patch

ROOT = Path(__file__).resolve().parents[2]
with patch.object(sys, "path", [str(ROOT / "scripts/release"), *sys.path]):
    import api_review


class ReviewTests(unittest.TestCase):
    head = "a" * 40

    def review(self, *pages, commit=None):
        replies = [json.dumps(pages)]
        if commit is not None:
            replies.insert(0, json.dumps(commit))
        with patch.object(subprocess, "check_output", side_effect=replies):
            return api_review.reviewed("plethu/recite", "42", self.head, commit is not None)

    def test_only_verified_owner_commits_cover_same_repository_changes(self):
        signed = {
            "sha": self.head,
            "committer": {"login": "plethu"},
            "commit": {"verification": {"verified": True}},
        }
        self.assertTrue(self.review(commit=signed))
        for change in (
            {"sha": "b" * 40},
            {"committer": {"login": "renovate[bot]"}},
            {"commit": {"verification": {"verified": False}}},
        ):
            with self.subTest(change=change):
                self.assertFalse(self.review(commit=signed | change))

    def test_approval_must_be_current_for_this_head(self):
        approval = {"user": {"login": "plethu"}, "state": "APPROVED", "commit_id": self.head}
        self.assertFalse(self.review([]))
        self.assertFalse(self.review([approval | {"commit_id": "b" * 40}]))
        self.assertFalse(self.review([approval | {"user": {"login": "visitor"}}]))
        self.assertFalse(self.review([approval], [approval | {"state": "DISMISSED"}]))
        self.assertFalse(self.review([approval], [approval | {"state": "CHANGES_REQUESTED"}]))
        self.assertTrue(self.review([approval], [approval | {"state": "COMMENTED"}]))

    def test_only_added_migration_notes_request_a_break(self):
        note = "- **Breaking in 0.4.0.** Use the replacement."
        with patch.object(subprocess, "check_output") as diff:
            for prefix in (" ", "-", "+# ", "++"):
                diff.return_value = prefix + note
                self.assertIsNone(api_review.migration("base", "head"))
            diff.return_value = "+" + note
            self.assertEqual(api_review.migration("base", "head").groups(), ("0", "4"))
