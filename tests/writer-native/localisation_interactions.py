"""Native PO editing, exact disk decisions, Save All and recoverable close."""

import json
import subprocess
import tempfile
import traceback
from pathlib import Path

from native_window import attach, key, type_text
from project_interactions import manuscript
from project_tools_interactions import command
from startup_interactions import field, fill
from writer_interactions import SOURCE, capture

PO = """#. file: scene.recite
#. block: opening
# translator note
msgctxt "ffee6p8"
msgid "The last tram waits."
msgstr "Le dernier tram attend."
"""


def reveal(window, label, prefix=False):
    """Expose a named control, independently of its visible field label."""
    _reveal(window, lambda: window.find(label, prefix=prefix), label)


def reveal_text(window, label, prefix=False):
    """Expose a read-only Text value which has no accessible control name."""
    _reveal(window, lambda: window.find_text(label, prefix=prefix), label)


def reveal_field(window, label):
    """Expose the editable field rather than a same-named heading."""

    def find():
        return next(
            (
                node
                for node, name in window.nodes()
                if name == label and window.call(node, "Accessible", "GetRole")[0] == 79
            ),
            None,
        )

    _reveal(window, find, label)


def _reveal(window, find, label):
    def locate():
        if find():
            return True, None
        scrollbar = window.content_scrollbar(label)
        return (False, scrollbar) if scrollbar else None

    visible, scrollbar = window.wait(locate, "control or outer scrollbar: " + label)
    if visible:
        return
    # A view that is still changing can retire the scrollbar it just exposed.
    settle(window)
    if find():
        return
    scrollbar = window.wait(lambda: window.content_scrollbar(label), "outer scrollbar: " + label)
    window.focus(scrollbar)
    key("Home")
    # Keys are handled asynchronously: page on only once each scroll has landed.
    settle(window)

    def page():
        if find():
            return True
        scrollbar = window.content_scrollbar(label)
        if scrollbar is None:
            return False
        window.focus(scrollbar)
        key("Page_Down")
        settle(window)
        return bool(find())

    window.wait(page, "scrolled control: " + label)


def settle(window):
    """Wait until two consecutive reads of the exposed controls agree."""
    previous = None

    def unchanged():
        nonlocal previous
        current = [name for _, name in window.nodes()]
        same = current == previous
        previous = current
        return same

    window.wait(unchanged, "view settled")


def open_catalogue(window, path):
    command(window, "Localise")
    show_queue(window)
    if not window.find("Catalogue path"):
        # Without a catalogue the path waits behind "Open a catalogue…"; with one, behind its files.
        window.act("Open a catalogue…" if window.find("Open a catalogue…") else "Catalogue files")
    reveal(window, "Catalogue path")
    fill(window, "Catalogue path", str(path))
    window.reveal_end("Open catalogue")
    window.act("Open catalogue")
    reveal(window, "Catalogue files")


def show_queue(window):
    def destination():
        for caption in (
            "Open translation queue",
            "Return to translation queue",
            "Catalogue files",
            "Hide catalogue files",
            # A project without a catalogue shows its empty state instead of a queue.
            "Open a catalogue…",
            # The queue itself is already showing.
            "Search translations",
        ):
            if window.find(caption) and window.enabled(caption):
                return caption
        return None

    caption = window.wait(destination, "translation destination ready")
    if caption in ("Open translation queue", "Return to translation queue"):
        window.act(caption)
        window.wait(
            lambda: (
                window.find("Catalogue files")
                or window.find("Hide catalogue files")
                or window.find("Search translations")
            ),
            "translation queue ready",
        )


def catalogue_action(window, caption):
    show_queue(window)
    if not window.find(caption) and not window.find("Hide catalogue files"):
        # The files open from the queue's head, which a long or enlarged queue scrolls away.
        reveal(window, "Catalogue files")
        window.act("Catalogue files")
    reveal(window, caption)
    window.act(caption)


def search_entries(window, query):
    """Type into the queue's filter; the queue filters as the text is typed."""
    show_queue(window)
    reveal_field(window, "Search translations")
    fill(window, "Search translations", query)
    push_button = int(window.api.Atspi.Role.PUSH_BUTTON)
    assert not any(
        name == "Search translations"
        and window.call(node, "Accessible", "GetRole")[0] == push_button
        for node, name in window.nodes()
    ), "no separate Search button"


def _translation(window):
    """The first translation field's name: "Translation" for a singular entry, or the first plural
    form's, such as "Translation, One: 0, 1"."""
    return next(
        (
            name
            for node, name in window.nodes()
            if (name == "Translation" or name.startswith("Translation, "))
            and window.call(node, "Accessible", "GetRole")[0] == 79
        ),
        None,
    )


def translation(window):
    return window.wait(lambda: _translation(window), "translation field")


def open_entry(window):
    reveal(window, "Open translation · ", prefix=True)
    window.wait(
        lambda: any(name.startswith("Open translation · ") for _, name in window.nodes()),
        "queue entry",
    )
    caption = next(name for _, name in window.nodes() if name.startswith("Open translation · "))
    window.act(caption)
    reveal(window, "Return to translation queue")
    name = translation(window)
    reveal_field(window, name)
    return field(window, name)


def details(window):
    """The beat row's details disclosure, named with its line id: "Translation details · <id>"."""
    return next(
        (name for _, name in window.nodes() if name.startswith("Translation details · ")), None
    )


def edit(window, value):
    window.wait(
        lambda: (
            ((name := details(window)) and window.find_action(name) and window.enabled(name))
            or ((name := _translation(window)) and window.enabled(name))
        ),
        "editable translation destination ready",
    )
    if not _translation(window):
        name = details(window)
        reveal(window, name)
        window.act(name)
        window.wait(lambda: window.expanded(name), "details disclosed")
        reveal(window, "Open translation entry")
        window.act("Open translation entry")
    name = translation(window)
    reveal_field(window, name)
    fill(window, name, value)


def run(api, bus, registry, binary, output):
    results = {"backend": "owned Wayland", "scenario": "localisation"}
    process = None
    try:
        with tempfile.TemporaryDirectory(prefix="recite-po-", dir="/tmp") as temporary:
            root = Path(temporary)
            project = root / "project"
            project.mkdir()
            (project / "recite.project.toml").write_text("format_version=1\n")
            source = project / "scene.recite"
            source.write_text(SOURCE)
            po = project / "fr.po"
            po.write_text(PO)
            with output.with_suffix(".writer.log").open("w") as log:
                process = subprocess.Popen(
                    [str(binary), "--project", str(project)], stdout=log, stderr=subprocess.STDOUT
                )
                window = attach(api, bus, registry, process)
                native = manuscript(window)
                before = window.text(native)
                window.focus(native)
                key("End", control=True)
                type_text("x")
                window.wait(lambda: window.text(native) == before + "x", "retained source draft")
                open_catalogue(window, po)
                capture(output, "-queue")
                open_entry(window)
                edit(window, "Le dernier tram part.")
                window.reveal_end("Reviewed translation")
                assert not window.has_state(
                    window.find_action("Reviewed translation"), "PRESSED"
                ), "reviewed toggle starts released"
                window.act("Reviewed translation")
                window.wait(
                    lambda: window.has_state(window.find_action("Reviewed translation"), "PRESSED"),
                    "reviewed toggle reports PRESSED",
                )
                window.act("Save translation")
                window.wait(
                    lambda: "Le dernier tram part." in po.read_text(), "explicit translation save"
                )
                assert "# translator note" in po.read_text()
                assert "fuzzy" not in po.read_text()
                assert source.read_text() == SOURCE
                results[
                    "translation_save_preserves_metadata_and_keeps_source_draft_independent"
                ] = True
                capture(output, "-entry")
                window.reveal_start("Return to writing")
                window.act("Return to writing")
                current = manuscript(window)
                assert tuple(current) == tuple(native)
                assert window.text(current) == before + "x"
                window.focus(current)
                key("z", control=True)
                window.wait(lambda: window.text(current) == before, "retained manuscript undo")
                key("y", control=True)
                window.wait(
                    lambda: window.text(current) == before + "x", "retained manuscript redo"
                )
                results["translation_workspace_retains_mounted_manuscript_and_native_undo"] = True
                command(window, "Localise")
                edit(window, "Un brouillon conservé.")
                disk = (
                    po.read_text()
                    .replace("Le dernier tram part.", "Le tram est parti.")
                    .replace("# translator note", "# external translator note")
                )
                po.write_text(disk)
                window.wait(
                    lambda: window.find_text("CHANGED ON DISK") and window.find_text("1 file"),
                    "external catalogue notice laid out",
                )
                reveal(window, "Save translation")
                window.act("Save translation")
                window.wait(
                    lambda: window.find_text(
                        "Catalogue save or recovery is incomplete:", prefix=True
                    ),
                    "conflict reported",
                )
                assert po.read_text() == disk
                window.reveal_start("Return to translation queue")
                window.act("Return to translation queue")
                window.wait(
                    lambda: window.find_text("Catalogue ready.", prefix=True), "queue restored"
                )
                catalogue_action(window, "Compare catalogue disk changes")
                window.wait(
                    lambda: window.find_text("Catalogue comparison ready.", prefix=True),
                    "catalogue comparison",
                )
                window.reveal_end("Keep translation drafts")
                capture(output, "-comparison")
                window.act("Keep translation drafts")
                window.wait(
                    lambda: window.find_text("Catalogue ready.", prefix=True), "kept local drafts"
                )
                assert po.read_text() == disk
                open_entry(window)
                assert window.text(field(window, "Translation")) == "Un brouillon conservé."
                results[
                    "disk_conflict_requires_inspection_and_keeps_the_chosen_draft_without_writing_po"
                ] = True
                window.document_action("Save all")
                window.wait(
                    lambda: (
                        "Un brouillon conservé." in po.read_text()
                        and "The last tram waits.x" in source.read_text()
                    ),
                    "source and catalogue Save All",
                )
                assert "# external translator note" in po.read_text()
                results["save_all_publishes_both_layers_and_preserves_external_po_metadata"] = True
                edit(window, "À retrouver après réouverture.")
                window.document_action("Close")
                window.wait(
                    lambda: window.find("Close and keep recovery"), "translation close guard"
                )
                capture(output, "-recovery-close")
                window.act("Close and keep recovery")
                assert process.wait(timeout=10) == 0
                process = subprocess.Popen(
                    [str(binary), "--project", str(project)], stdout=log, stderr=subprocess.STDOUT
                )
                window = attach(api, bus, registry, process)
                manuscript(window)
                open_catalogue(window, po)
                open_entry(window)
                assert (
                    window.text(field(window, "Translation"))
                    == "À retrouver après réouverture."
                )
                assert "Un brouillon conservé." in po.read_text()
                results["close_recovery_restores_translation_drafts_without_publishing_them"] = True
                window.document_action("Close")
                window.wait(lambda: window.find("Save all and close"), "saved close continuation")
                window.act("Save all and close")
                assert process.wait(timeout=10) == 0
                assert "À retrouver après réouverture." in po.read_text()
                results["save_all_and_close_harvests_catalogue_and_source_before_exit"] = True
    except Exception as error:
        results["error"] = repr(error)
        results["error_traceback"] = traceback.format_exc()
        if process is not None and process.poll() is None:
            capture(output, "-error")
    finally:
        if process is not None and process.poll() is None:
            process.terminate()
            process.wait(timeout=5)
    output.write_text(json.dumps(results, ensure_ascii=False, indent=2) + "\n")
    print(json.dumps(results, ensure_ascii=False))
    return "error" not in results
