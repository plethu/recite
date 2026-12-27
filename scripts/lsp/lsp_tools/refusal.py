"""Whether a server can read every dialogue file in a project."""

import tempfile
from pathlib import Path

from .client import Client


def refusal(binary, root):
    """The first problem the server reports in the project's dialogue, or None."""
    sources = sorted((root / "src").glob("*.recite"))
    with tempfile.TemporaryDirectory(prefix="recite-lsp-refusal-") as config:
        client = Client(binary, Path(config))
        try:
            client.request("initialize", {"rootUri": root.as_uri(), "capabilities": {}})
            client.send("initialized", {})
            for path in sources:
                client.send(
                    "textDocument/didOpen",
                    {
                        "textDocument": {
                            "uri": path.as_uri(),
                            "languageId": "recite",
                            "version": 1,
                            "text": path.read_text(),
                        }
                    },
                )
            # A file opened early can be checked before the files it refers to are open.
            for path in sources:
                client.send(
                    "textDocument/didChange",
                    {
                        "textDocument": {"uri": path.as_uri(), "version": 2},
                        "contentChanges": [{"text": path.read_text() + "\n"}],
                    },
                )
            for path in sources:
                client.diagnostics(path.as_uri(), 2)
            published = {
                message["params"]["uri"]: message["params"]["diagnostics"]
                for message in client.notifications
                if message.get("method") == "textDocument/publishDiagnostics"
                and message["params"].get("version") == 2
            }
        finally:
            client.close()
    for path in sources:
        for diagnostic in published[path.as_uri()]:
            line = diagnostic["range"]["start"]["line"] + 1
            return f"{path.relative_to(root)}:{line}: {diagnostic['message']}"
    return None
