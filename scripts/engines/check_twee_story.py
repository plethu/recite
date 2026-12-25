"""Checks that a story compiled by Tweego starts, and that its links lead somewhere."""

import re
import sys
from html.parser import HTMLParser
from pathlib import Path


class Story(HTMLParser):
    def __init__(self) -> None:
        super().__init__()
        self.start = ""
        self.passages: dict[str, dict[str, str]] = {}
        self.current: str | None = None

    def handle_starttag(self, tag: str, attrs: list[tuple[str, str | None]]) -> None:
        values = {key: value or "" for key, value in attrs}
        if tag == "tw-storydata":
            self.start = values["startnode"]
        elif tag == "tw-passagedata":
            self.current = values["name"]
            self.passages[self.current] = {"pid": values["pid"], "text": ""}

    def handle_endtag(self, tag: str) -> None:
        if tag == "tw-passagedata":
            self.current = None

    def handle_data(self, data: str) -> None:
        if self.current is not None:
            self.passages[self.current]["text"] += data


def main(path: Path) -> None:
    story = Story()
    story.feed(path.read_text(encoding="utf-8"))
    if story.start not in {passage["pid"] for passage in story.passages.values()}:
        sys.exit(f"{path.name}: the story has no start")
    links = 0
    for name, passage in story.passages.items():
        for target in re.findall(r"\[\[.*?->(.*?)\]\]", passage["text"]):
            links += 1
            if target not in story.passages:
                sys.exit(f"{path.name}: `{name}` links to `{target}`, which isn't there")
    print(f"{path.name}: {len(story.passages)} passages, {links} links")


main(Path(sys.argv[1]))
