"""Keep every just recipe a single word; variants are parameters and flags."""

import json
import re
import subprocess
import unittest
from pathlib import Path

ROOT = Path(__file__).resolve().parents[2]
ONE_WORD = re.compile(r"_?[a-z]+")


def recipes(module, prefix=()):
    for name in module["recipes"]:
        yield (*prefix, name)
    for name, child in module.get("modules", {}).items():
        yield from recipes(child, (*prefix, name))


class CommandNameTests(unittest.TestCase):
    def test_recipes_and_modules_are_single_words(self):
        dump = subprocess.check_output(
            ["just", "--dump", "--dump-format", "json"], cwd=ROOT, text=True
        )
        names = list(recipes(json.loads(dump)))
        self.assertTrue(names)
        for path in names:
            for word in path:
                self.assertTrue(ONE_WORD.fullmatch(word), " ".join(path))


if __name__ == "__main__":
    unittest.main()
