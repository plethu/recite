# Writer design decisions

Design councils and regression reviewers read this before proposing anything. It holds what the
maintainer has settled, so a new pass builds on it instead of reopening it. Newest entries first.
Each signed-off pass adds one entry with the baseline commit it produced.

## Standing decisions

These predate the gallery and come from #256 and `assets/identity/README.md`.

- **Audience.** Narrative designers and writers who author branching dialogue for games, often in
  long sessions alongside a source editor and an engine. Writer is a professional tool: reading and
  writing comfort comes before novelty.
- **Identity.** Restrained risography: two inks on paper with print typography. Plum, ink, paper,
  riso teal, text-safe teal, mint and overprint navy are the inks; values live in the identity
  README and `recite-writer-session`'s palette.
- **Text colour.** Riso teal is a plate ink at 3.8:1 on paper and is never text there. Text is plum,
  ink or text-safe teal. Mint may be text on the navy status bar and in dark mode. Every new colour
  gets a contrast row and a palette test.
- **Texture.** Grain never sits behind prose, code or the reading surface. Misregistration and the
  print offset appear only in identity assets, hero and empty states, never on controls.
- **Type.** Fraunces for display and identity, Literata for the manuscript, IBM Plex Sans and Mono
  for interface and source. Other scripts use named system fonts.
- **Structure.** A paper sidebar, a tab row that is always present, a one-row toolbar and an ink
  status bar. Script reads as a manuscript: speaker labels in the margin, destinations inline, an
  end-mark and folio. Map has a dot grid, teal return edges and offset cards.
- **Tokens.** `presentation/tokens.rs` owns the spacing scale (4, 8, 12, 16, 24, 32, 48), the
  interface type roles, which scale with the UI, and the sheet roles, which follow the reading size
  with floors. Views compose tokens and helpers from `presentation/` rather than hard-coding
  colours, sizes or gaps.
- **UI scale zooms the sheet.** The Reading size setting is the sheet's size at 100%. The UI scale
  zooms the whole sheet as a browser zooms a page: lines, replies, numbers, labels, destinations,
  the scene title (Display, 1.6R), beat headings (Beat, 1.1R) and the folio, with their 11 and 13px
  floors, and the grid's measure and columns, which are set in ems. Where the pane is narrower than
  the zoomed measure the text reflows. Controls on the sheet zoom with it and never fall below the
  interface's own size, so no text or target is smaller at 200% than at 100%.
- **One display line per sheet.** The scene title is the sheet's only Fraunces display line. Beat
  headings are Literata semibold at 1.1R (22px at R20), a face change and a 1.45 size ratio below
  the title, so an empty beat named like its scene no longer reads as a second title, and the same
  metrics on every beat, so selecting one never reflows. This is the one deliberate shrink against
  the baseline (headings were 32px). A beat that ends the conversation ends with the end mark flush
  left on the text column and a faint dotted rule running right; an empty beat keeps it, because it
  still says the conversation ends there. The insertion affordances' plus hangs in the margin column
  with its end on the margin labels' right edge.
- **Controls.** One state table (`presentation/theme/states.rs`) styles every control class; wells
  share one look. Every one-of choice is a segment on one tonal track; only Write | Localise are
  tabs.
- **Slips and backdrop.** Menus, pickers and modal panels are slips: floating paper with a 1px ink
  edge and a hard stock offset. Behind a modal slip the backdrop is a static overprint dim under a
  paper-toned print texture; nothing blurs or animates.
- **Modal surfaces.** Pickers open 640px wide 72px from the top over the backdrop, one 32px line per
  result in a virtual list with no paging. The close decision is a slip over the dimmed document.
  Settings is a 360px side sheet over the live workspace, whose manuscript is the preview. Each
  takes focus as it opens, returns it as it closes, and closes on Esc.
- **Tool sheets.** Tool and Localise screens share Script's toolbar. Each sheet opens with its title
  in Display, its own actions and a named Return to writing icon; Open in editor, Save all and Close
  live in the Workspace menu.
- **Galley.** Script is one continuous scene on a sheet grid (`presentation/grid.rs`): pad, margin
  column, measure capped at 68 characters, destination column. Every beat is set at the same
  metrics; only the selected one mounts fields, so choosing a beat never reflows the page. A sticky
  running head and foot carry the place. Below a 480px measure the paper goes full-bleed.
- **Printer's marks, not margin bars.** One family from a press sheet, painted around the work and
  never on its words, the same in the galley, the lists and on map cards (`presentation/marks.rs`).
  The current beat has crop marks: at each corner a pair of 2×8 ticks 4px off the corner, pointing
  outward, in the sheet pad and the space between beats (doubled at 200%, capped 4px inside the pad;
  6px ticks 2px off on a full-bleed page); a map card has them outside its stock offset, and in the
  scene list the current beat is the selected row. The current line has no mark: its field shows it.
  Unsaved work is an 8px plum halftone dot, in the sheet pad beside the changed line or heading, in
  a trailing slot every scene row keeps, and in a card's top-trailing corner. A selected list row
  keeps its plate and has a 2px ink underscore under its words. Banners are errata slips (floating
  paper, a closed 1px boundary edge, a 3px stock offset and a plum caps lead-in). A problem keeps
  its error wedge. In monochrome the ticks and the dot are both ink and differ by shape alone.
  Nothing takes layout room, input or a name; only the galley's wedge takes focus. These replace the
  leading-edge bar, which marked the current beat, unsaved work, selected rows and banners alike:
  the maintainer found it out of keeping with the print identity and a lazy substitute for design,
  and it hid unsaved work on a line under the beat's own bar. The toolkit layer's bar runs along the
  bottom only, so the leading bar cannot return.
- **In place, not forms.** A change happens on the object it changes. Rename beat (F2, the command
  or the heading's pen) turns the selected beat's heading into a field; F2 or a double-click on a
  sidebar beat row or a map card does the same to that row or card (in Map the command renames on
  the selected card, and a card's double-click renames rather than opens: Enter and Open script open
  it). Enter reviews the project rename and a slip under the field says what it changes ("Renames a
  to b in 3 references across 2 files") with Rename, Review all changes and Cancel, stacked in the
  narrow sidebar; Esc cancels and focus returns to where it was, or to the row or card under its new
  name when the field took its place. Rename stages one Undo step and the status line offers Undo;
  only a refused rename opens the full page. Insertion affordances ("+ Line", "+ Reply", "+ Beat")
  sit after the beat, never between rows, so choosing a passage never moves another; Line and Reply
  insert after the passage being written when it is of their kind. The passage being written offers
  its choice on the label itself: its margin speaker label and its destination are the controls
  (Label style: borderless, a focus ring inside the edge, the words where the resting label's are,
  at least 24px tall), `expanded` while their combobox slip hangs from them. A slip opens on the
  current value, says "Find speaker" or "Find destination" before anything is typed, and drops the
  kind column when every result is of one kind. A resting reply's destination stays the toggle that
  shows the destination's opening.
- **Filter as you type.** Search fields filter on every keystroke and have no Search button; a list
  states its count under the field ("6 declarations", "1 of 6 declarations") and scrolls as one
  virtual list of 32px rows with a plate selection. A declaration's prose wraps in a named,
  non-focusable detail area that scrolls beside the list rather than paging; a single unbroken token
  ends in an ellipsis and keeps its full text as its accessible name. Paging survives only for
  reports too long to mount at once.
- **Sheet heads and banners.** A sheet head holds the sheet's own actions, one of them Primary, and
  stacks them on a second row below 640px. Changes from outside Writer arrive as a banner at the top
  of the affected sheet (Changed on disk · Compare · Keep mine · Use disk version), which settles
  the open document in one checkout; the merge page opens only when needed.
- **Commands with results.** Build is a command: its progress is the status sentence with Cancel
  build beside it, and its result waits on a slip above the status line; the build page opens only
  for a failure's report or to choose outputs. The status sentence is one line ending in an
  ellipsis; assistive technology reads it whole.
- **Master and detail.** A list of records sits in a 320px column beside the chosen record from
  720px and stacks above it below. A record's fields read as a definition list: names in Plex Mono
  ink, types or values in muted Sans.
- **Toggles.** A state that is on or off is a named toggle holding the pressed sink (Reviewed, Pin
  reference); a disclosure says expanded or collapsed (Translation details). A choice that cannot
  apply is hidden rather than shown disabled when hiding changes neither Tab order nor
  discoverability: while Preview uses the source language only, the language search is not mounted.
- **Motion.** Nothing animates differently from the platform; reduced motion is unchanged. Motion
  added later must answer a user action and honour the reduced-motion preference.
- **Vocabulary.** Writer says scene, beat and reply; the docs glossary maps those to block and
  choice.

## Log

### 2026-11-17 · v1 polish pass (council rounds 1–9)

- **Request.** A final GUI cleanup and polish for v1:
  - better use of space and a stronger type hierarchy in Script;
  - inline mutations instead of forms;
  - modern controls;
  - one spacing scale that is neither cramped nor loose;
  - a dimmed backdrop with print texture.

  After round 8, the maintainer rejected the leading-edge bar used for the current beat, unsaved
  work, selected rows and banners. They called it out of style with the product and a lazy
  substitute for better design.
- **Direction.**
  - Script is one continuous galley. The 32px Fraunces scene title is the only display heading;
    beats are 22px Literata semibold.
  - Only the line being written is a field. Read-only lines keep identical metrics, so nothing moves
    on selection, and ids sit in the margin.
  - Rename, insertion, speaker and destination choice happen in place. Build, preview configuration
    and disk changes settle in slips and banners rather than pages.
  - Settings is a modal side sheet that the toolbar's Workspace control toggles.
  - Interface scale zooms the manuscript.
  - The leading-edge bar is gone. The replacement is one family of printer's marks:
    - crop-mark ticks outside the current beat and the selected map card;
    - an 8px plum dot for unsaved work, in the sheet pad and in a slot reserved on every scene row;
    - an ink underscore under a selected row's words;
    - errata-slip banners with a plum caps lead-in.
  - `material::Bar` draws only along the bottom.
- **Patterns relied on.**
  - Stable placement, direct manipulation, and progressive disclosure.
  - Undo over confirmation, and visible system status in the status line.
  - Recognition over recall in pickers.
  - Print conventions: galley proofs, crop marks, editor's margin marks, errata slips, tint plates.
- **Rejected.**
  - Scaling only headings and labels at 200%.
  - A hatch backdrop.
  - Reserving an id line under every row.
  - A disclosure for raw effect syntax.
  - 32px Accept / Keep chips, which stop centring their labels.
  - 20px beat headings.
  - The band banner, and the slip without its stock offset.
  - Keeping "+ Line" words on the text edge with a wider gap.
- **Dissent recorded.** One member preferred a 10px outlined square for unsaved work and no ": END
  :" in empty beats. Another preferred the banner without its offset. The maintainer saw each
  alternative rendered side by side and chose the built option.
- **Maintainer feedback.**
  - Round 4: poor use of space, forms, dated controls, and spacing both cramped and loose.
  - Round 9: replace the left-hand border everywhere.
  - Sign-off: the recommended option on all fifteen decisions, including keeping
    `PoDocument::refreshed_keeping` and merging as one pull request.
- **Accessibility evidence.**
  - Gallery comparisons against the pre-pass capture show no accessibility regressions at 1x or 2x.
  - New palette contrast rows cover the crop ticks, unsaved dot, underscore, banner edge and lead-in
    in light, dark and mono.
  - Marks tests check geometry, no overlap, no hit-testing, identical row bounds when selected, and
    that mono luminance tells current, unsaved and plain apart.
  - A Tab walk was run. Mono, minimum-window and 200% frames were checked.
  - The beat heading is the only text made smaller on purpose, from 32px to 22px; it stays above the
    20px reading size.
  - The AT-SPI probes in `tests/writer-native` were updated but not run here, because the container
    has no Wayland host.

### 2026-12-01 · Coverage sheet (council rounds 1–2)

- **Request.** A Writer sheet for `recite coverage` (#240). It runs every project fixture from a
  chosen scene and lists what the fixtures miss, and each item opens its line in the script.
- **Direction.** A quiet proof list, not a dashboard.
  - The heading is a sentence that names each kind ("5 beats and 3 replies not reached"). A one-line
    summary of the counts sits under it.
  - Rows are two lines: the words, with the beat and what no fixture did beneath them. A beat no
    fixture entered is one row that stands for what it holds.
  - Quoted lines and replies are set in a new Quote role (Literata 500, 14/20). Beats and branches
    stay in Control.
  - The last opened row keeps its plate and underscore and takes focus on return.
  - Out-of-date, stopped and unreadable runs are errata slips. The out-of-date slip carries "Run
    fixtures", the same name as the head's action.
  - The empty state gives the manifest line to add and an "Open project file" action.
  - Scenes and beats are named by their ids as written.
- **Patterns relied on.** Recognition over recall, visible system status, stable placement, one name
  per action, errors that say how to fix them, empty states that invite the next action, and
  progressive disclosure for the scene picker.
- **Rejected.**
  - Per-kind bars, because they read as a dashboard.
  - A slot reserved for slips.
  - A combobox for more than four scenes (deferred).
  - Disabling rows of a stale list.
  - Rows grouped under beat headings (option 1B).
  - Wrapping long rows (option 2B).
- **Dissent recorded.**
  - In round 1 each member wanted a different grouping: dot-leader contents, a galley margin grid,
    and margin labels.
  - Open notes: muted text on the selection plate (the same pair as Declarations), and a faint frame
    on a selected, unfocused mono row.
- **Maintainer feedback.**
  - Each choice was shown with both options rendered.
  - Picks: a flat list (1A), ellipsis with the full accessible name (2A, held loosely), Literata
    quotes (3B, with #399 to revisit other 14px text), and the "Open project file" action (5B).
  - Names made up from ids are out. The sheet shows ids now; #400 adds optional scene titles and
    #401 removes `display_name` across Writer.
- **Accessibility evidence.**
  - The comparison report shows no accessibility regressions. The coverage scenes are new.
  - Palette contrast tests pass.
  - Rows are at least 49px tall, each row is one Tab stop and the list itself is not, and each row's
    accessible name is "words · context".
  - Mono, minimum-window and 200% frames were checked. At 200% the sheet scrolls to the opened row.
  - The `flow.coverage-tab` strip, also in mono, walks Run fixtures, Copy link, Close, the scene
    picker, Open fixture and then each row.
- **Regression review.**
  - Starting a run removed the focused control; Run fixtures now stays enabled, a second press
    queues one more run, and a non-Write screen that loses focus restores it to its pane.
  - The 200% and opened frames were captured mid-run and showed the script; scenes now wait for
    navigation, and the two "text shrank" entries this produced compare against those wrong frames.
  - Added: the run result and "Running fixtures…" in the status line, "Open fixture" on stopped
    slips with a loop hint, "Open project file" for unreadable manifests, list room for slips, and
    the stale and empty scenes at the extremes. The maintainer confirmed the sign-off still holds.

### 2026-12-02 · Scene titles on the coverage sheet

- **Request.** Name scenes by an optional `[[scenes]].title` rather than a name made up from the id
  (#400), as option 4B of the coverage review.
- **Direction.** The scene picker shows a scene's title when it has one and its id otherwise. The
  gallery's relay scene is titled "Relay Hub" and harbour is not, so both cases show.
- **Accessibility evidence.** No regressions; the picker's radio button takes the title as its name,
  so the comparison lists "relay" as renamed and focus as moving to "Relay Hub".

### 2026-12-02 · Names as written

- **Request.** Stop making names from ids by capitalising them and turning underscores into spaces
  (#401). Show ids and file names exactly as written, and drop the `.recite` extension.
- **Direction.** Beats, scenes, reply targets and speakers show their ids. Files show their path
  without `.recite`; the sidebar adds the folder only when two files share a name. Search in the map
  and Localise still matches a space typed for an underscore.
- **Rejected.** Keeping `.recite`, which every source file shares and which cut long names at the
  minimum window; speaker display names on map cards alone, which would disagree with the script and
  picker until Writer keeps the schema loaded (#403).
- **Maintainer feedback.** Before and after frames, with and without `.recite`, were shown side by
  side; the maintainer chose the recommendation for both.
- **Accessibility evidence.** Every accessible name follows its visible text. The "text shrank"
  entries match a smaller label that now shares a name with a larger one, such as the 12px folio
  foot and the file tab both reading `relay_hub`; no text changed size.
- **Regression review.** Three gallery steps still named controls by the old made-up names, so the
  first bless showed no destination slip and no focused beat; they now use ids, and the frames match
  main's. The close dialog, folio foot, pinned snapshot and examples list also drop `.recite`.

### 2026-12-06 · A stacked head's caption at the minimum window

- **Request.** Found by the Configure preview council (#447): at the minimum window the Preview
  caption wrapped to two lines and its second line sat on the Continue plate (#452).
- **Direction.** A stacked sheet head sets its caption at its column's width (the head less the link
  and close icons), so the grid measures the wrapped height and the actions start below the last
  line. Every `sheet_head` user was recaptured at the minimum window; only Preview wraps.
- **Rejected.** A `flex(1)` caption, which the grid sized before settling the column's width; a
  toolkit change to the grid's row sizing, which a test did not show to be the cause.
- **Follow-up.** The wide, unstacked head overruns the same way when its caption wraps (#453). The
  2026-12-07 entry fixes the grid's row sizing and removes this direction's hand-set caption width.
- **Accessibility evidence.** No regressions. A stacked caption's label now spans its column, so the
  a11y bounds of 14 frames widen with no change to their names, roles or text.

### 2026-12-06 · Configure preview at 200% (council round 1, two iterations)

- **Request.** At 200% the Configure preview slip squeezed under the Preview head, leaving a pane
  too short to show one value with its error (#447): 119 px at 1200×800 and about 43 px at 1280×720,
  where a value needs about 162.
- **Direction.** The slip hangs under the head while the room below holds one complete value group,
  and otherwise lies over the head, 8 px below the paper top, so the sheet's edge and the slip's
  stock still show. One comparison picks the placement, from tokens (227 px at 100%, 352 px at
  200%). The host measures the head and the room, and the slip's widget tree is the same in both
  placements. In the gallery it lies over the head at 200% and hangs exactly as before elsewhere.
- **Refused values.** A value Restart refused takes the invalid field style and reports its error to
  assistive technology. The hint is the error wedge followed by "Error: Enter a whole number." in
  the error ink, as a refused beat name reads. Review current inputs shows the reviewed group, from
  label to hint, whole: the reviewed group is never cut, and other content in the pane scrolls
  normally. In that review the help line reads "The preview stopped at the marked value. Changes
  apply to the next run.", true whether Start or Restart was pressed.
- **Configure….** It reports expanded while the slip is open, and pressing it again puts the slip
  away, through the disclosure helper that Context and Trace beside it use. The council's direction
  named the pressed plate; all three members preferred one convention in the row, and the maintainer
  agreed. The gallery's a11y capture does not record `expanded`, so a geometry test asserts it.
- **Closing.** Closing returns focus to whatever opened the slip, Configure… or Review current
  inputs, and to the preview when that opener has gone, as a Workspace menu item has by then. The
  slip keeps Tab inside it and has no backdrop. A primary press outside it puts it away and goes no
  further, so it does not also act on what lies beneath; while the slip hangs, the head above it
  counts as inside, so Restart preview acts at once and the slip stays open until the run starts, as
  before. Raised at 200%, the slip covers the head and is put away before restarting; an action
  inside the slip is #457. A press while text is being composed goes no further and leaves the slip
  open. The slip's placement box takes no pointer events, so the head beside a hanging slip stays
  pressable and hoverable.
- **Scrollbar.** The pane's overlay scrollbar runs in the slip's right margin, and the fields keep
  their ring room clear of it, so a focused field's ring is never under the thumb.
- **Patterns.** Stable placement chosen by one comparison; errors shown with their fix; visible
  status; progressive disclosure. Settings at 200% is the precedent for an overlay that takes the
  room it needs.
- **Rejected.** Tightening the slip's own chrome, which cannot reach 162 px; collapsing the head's
  caption, which moves the actions; a side sheet or window-level dialog at large scale, which gives
  one command two kinds of surface and hides the run; opening the inputs into the flow, which pushes
  the transcript down; capping fields at the field column, which never binds here; padding the end
  of the pane so the reviewed group can sit at its top, which adds blank scroll range for everyone.
- **Dissent.** One member wanted a short slip to keep hanging whenever its whole content fits; one
  wanted the raised slip 16 px below the paper top; one would set "Interpolation values" at Control
  weight. One wanted a 1 px ink rule on a scrolled edge, which needs the scroll offset at paint
  time; the maintainer left it out for now.
- **Maintainer feedback.** Signed off with the council's recommendation on every open choice: a
  press outside closes the slip, no continuation rule, and the section heading at Section size.
- **Measurement.** The host measures the head and its room whenever the preview shows, so the slip
  opens in place, including after the failure panel appears; Configure… is measured while the slip
  is open, and the first open in a session may still paint one frame at the paper's right edge.
- **Accessibility evidence.** No regressions; the comparison's only change to justify is the scene
  now starting a run, so "Start preview" reads "Restart preview". Palette rows check the error wedge
  on the slip's paper at 3:1 in light, dark and mono, beside the existing 4.5:1 row for error text.
  Tests cover the placement rule at 1x and 2x and at 1280×720/200%; the fields clearing the
  scrollbar and the expanded state at 100% and 200%; Start preview taking a press beside the open
  slip; focus returning to the opener, and to the preview after opening from the Workspace menu; and
  a press outside closing the slip, but not one on the head, by another button or during
  composition. The Tab-walk strip and a 1280×720 gallery frame were not captured; the gallery's 200%
  window is 1200×800.
- **Regression review.** Found the opener-gone focus return, the placement box hiding the head from
  the pointer, the outside press swallowing Restart, other buttons and composition, the help line
  naming Restart after a failed Start, the slip opening at a stale height, and policy and comments
  left in the frontend; each is fixed as above, with the outside-press policy on `Modal` in
  `recite-writer-app`. Its preferred fix for Restart at 200%, an action inside the slip, changes the
  design and is #457.

### 2026-12-07 · A wide head's wrapped caption

- **Request.** At the minimum window the Source updates caption wraps beside the head's actions and
  its last line ran into the first file heading (#453). The maintainer chose to measure in layout
  rather than stack the head whenever its caption would wrap.
- **Direction.** Masonry's grid now sizes its columns first and measures each child's height at the
  width of the columns it spans, in layout and when a parent measures the grid (plethu/xilem
  `c320c7ed` and `2ae3b935`, with a fixed-input test of both paths). Upstream measured every child
  at the grid's full width, which caused both this and #452, so the stacked head's hand-set caption
  width is removed. #452's rejection of a grid change rested on a test that did not isolate it; the
  fork test fails on the old sizing.
- **Council.** Three members, one round: presentable, no blocking issues. Only `tools.updates--min`
  changed; the actions re-centre on the taller title block, as at 100%.
- **Follow-up.** A wrapped caption can end its first line on a "·" separator.
- **Accessibility evidence.** No regressions. 16 a11y files change bounds only: head captions now
  hug their text instead of spanning the column, and `tools.updates--min` moves 20 px down below the
  head. No name, role, focus or target size changes.

### 2026-12-07 · Restarting from the Configure preview slip (council rounds 1–2)

- **Request.** At 200% the Configure preview slip lies over the preview head, so restarting took two
  steps: put the slip away, then press Restart (#457). The maintainer chose an action in the slip's
  heading row, named from the same caption as the head's, shown only while the slip lies over the
  head.
- **Direction.** `Writer::trial_submission` in `recite-writer-app` gives the start, restart or apply
  action one face, name and state for the head and the slip; the slip sets it on the tonal plate.
  While the slip covers the head, the head is inert and hidden from assistive technology, and the
  slip carries what the head would show: under its static help, a status line with how the run is
  going or how it ended, and the head's ways on beside it: Cancel preparation, Review current
  inputs, Return to unfinished edit. The slip still stays open until the run starts. When a control
  marked to hand focus on becomes unavailable, as the slip's action while the preview prepares, a
  modal surface gives focus to its marked successor, Cancel preparation, before its default.
- **Patterns.** Visible system status; a stable way out; an action keeps one name throughout.
- **Rejected.** The action in every placement, which shows Restart twice at 100%; Cancel beside the
  action in the heading row, where a second press on Restart would cancel the run and "Cancel" reads
  as dismissing the slip; short faces in the slip that differed from the head's.
- **Council.** Three members, two rounds; round one found the slip hid Cancel and the status and
  that focus had nowhere to go. Dissent: a wider gap before the close icon (kept at 8 px), and Enter
  in a value field to start the run (out of scope).
- **Maintainer feedback.** Signed off as presented; the regression review's fixes were shown again.
- **Regression review.** Found that a run started from the slip reported no outcome, that the focus
  successor fired on any focus loss, that the covered head stayed in the accessibility tree, that
  static help had become a live region, and the Cancel placement and naming above; each is fixed as
  described.
- **Known defect.** While a run prepares, the head's own action row runs past the paper edge at 200%
  and at the 900×650 window, where Trace leaves the window (#466). The head did this before; the
  frames are baselined with it, not as accepted design.
- **Accessibility evidence.** No regressions. The comparison's changes to justify are the covered
  head's controls leaving the tree while the slip lies over it. Tests cover the action only over the
  head, the run line's Cancel under the action at 900×650 and 200%, focus moving to the marked
  successor, and an unmarked control falling back to the default.

### 2026-12-07 · Quoting the script in Writer's rows (council rounds 1–3)

- **Request.** The coverage sheet introduced a Quote role, Literata 500 at 14/20, for the script's
  own words inside interface rows; #399 asked which other surfaces should use it. The maintainer
  asked for the council to find where it makes sense.
- **Direction.** Rows where the writer scans for or picks a line set the line's words in Quote, in
  ink: passage lookup and find in project share the row evenly between the locator and the words,
  and the entry's "Nearby source" quotes the neighbouring lines, still selectable, under a muted
  label that names the speaker. Each half marks the match it holds, bold and underlined so it never
  relies on colour: a stable id, beat or speaker in the locator, the words in the quote, which opens
  at most twelve characters before its match so the match shows at 200%, while the row's name reads
  the excerpt from its start. The specimen shows the role.
- **Kept.** Places where the writer reads, translates or compares stay at the reading size: the
  localisation queue, source column and excerpts, and the reference panel. Disk comparison and trace
  values stay mono as file text and data. Source update rows stay at reading size: Quote would take
  them from 20 to 14 px, which the rules count as text shrinking.
- **Patterns.** Recognition over recall; one style for one kind of content.
- **Rejected.** Words leading a result row with the locator trailing in muted Meta, which hid a find
  result's file and beat at 200%; Quote in the source update rows.
- **Council.** Three members, three rounds. Round two found the locator truncated at 200%, fixed by
  the even split. Dissent: one member preferred the words first; members split on the unapplied
  field draft in the disk comparison, left in Literata at 16 px.
- **Maintainer feedback.** Signed off as recommended: the locator first with an even split, and the
  field draft unchanged.
- **Regression review.** Found that clearing the emphasis from the locator left a stable id or
  speaker match unmarked, that the excerpt's 40-character lead put the match past the ellipsis, and
  that the quoted nearby source had lost text selection and had no frame; that frame, once added,
  showed the speaker set as script. Each is fixed as described; `localise.nearby` and a locator-only
  query in the find and passage stills now show them.
- **Accessibility evidence.** No regressions. Picker text grows from 12 to 14 px; rows stay 32 px; a
  passage result's name is unchanged, and a find result's name now reads its locator then its words;
  the match emphasis holds in mono.

### 2026-12-07 · Plural forms say which counts they cover

- **Request.** A plural entry labelled its fields "Translation form 1", "Translation form 2" and so
  on, so a translator had to work out from the gettext rule which counts each form covers (#449).
  The maintainer chose CLDR category names where they are true for the catalogue, with counts from
  the catalogue's own rule.
- **Direction.** Writer walks the rule over counts 0 to 1000 and shows each form's first three runs:
  "One · 1, 21, 31, …", "Few · 2–4, 22–24, 32–34, …", "Many · 0, 5–20, 25–30, …". A form takes its
  CLDR name only when the catalogue's language is known and every count in the walk falls in the
  same category under both the rule and CLDR; otherwise it is "Form N", as for gettext's Welsh rule.
  A form the walk leaves empty tries a few counts up to two million, so a CLDR-aligned French rule
  names its "many" form; agreement past 1000 is checked only there, so gettext's classic French rule
  keeps "One" and "Other" though CLDR puts millions in "many". The field's name carries the same
  words, with ranges and the continuation spoken ("Translation, Many: 0, 5 to 20, 25 to 30 and
  more"). A one-form rule reads as a singular entry. The label no longer repeats the catalogue under
  every form; compact chrome, which leaves out the sheet head, names it once above the forms.
- **Patterns.** Recognition over recall; an accessible name that contains the visible label.
- **Rejected.** CLDR names without checking the rule against them, which would mislabel a catalogue
  whose rule differs; an ellipsis without a comma, which reads like Writer's truncation.
- **Council.** Three members, two rounds. The first round's one blocking finding was the en dash in
  spoken ranges, which screen readers drop at default punctuation levels.
- **Deferred.** More space above each form label, a heavier category name, and the source passage
  repeated above every form in stacked layouts.
- **Accessibility evidence.** No regressions. Plural fields gain counts in their names; singular
  fields in the entry and passage views drop a "form 1" they never had. The new `localise.plural`
  scene shows a Russian entry in every variant. Spoken names were read from the a11y tree, not
  through Orca or NVDA.

### 2026-12-07 · Speakers by their schema display name

- **Request.** Show speakers by the schema's `display_name` wherever Writer names them, falling back
  to the id (#403), now that Writer keeps the last valid schema outside the Declarations sheet.
- **Direction.** A single lookup resolves speaker names in the script margin, the speaker control
  and picker, map cards, the preview galley, Nearby source, Localise's beat view and find results.
  The script, catalogues and saves keep the id. The picker shows the id beside each name in muted
  ink at the same size and weight, gives each row a screen-reader name such as "Ivo Marsh, ivo", and
  still finds speakers by id. In the margin, a long name wraps between words in both resting labels
  and the speaker control for the line being written; the control grows to fit. The control's
  chevron and padding hang outside the column into the paper's pad, so resting labels and the
  control both use the full column width and choosing a line never re-wraps or moves its speaker.
  Where the paper's pad is narrower than the chevron, as on full-bleed paper at 200%, both wrap
  narrower by the difference. If a single word is wider than the column, it breaks mid-word rather
  than running into the script. A find result keeps its speaker whole beside the location,
  shortening the location instead. Map cards and find results separate beat, speaker and line with
  commas in their accessible names. The line's stable id under the label keeps its ellipsis because
  it is a single token and screen readers read it in full. The gallery's schema names `ivo` "Ivo
  Marsh" and `lea` "Léa", and a separate gallery still shows names longer than the margin.
- **Rejected.** Clipping a long name at the column edge. Keeping every word whole, which let long
  words run past the margin into the script; the regression review caught this with ordinary names
  such as "BARTHOLOMEW" in the narrowest window. Setting the speaker above the line when a word
  doesn't fit, which remains the alternative if breaking words reads badly. A Writer-only widget to
  wrap the speaker control beside its chevron, dropped in favour of letting `Flex` shrink an item in
  the fork (plethu/xilem#16). Wrapping resting labels to the width left beside the control's
  chevron, which broke seven-letter words such as "KESSLER" in the narrowest window.
- **Regression review.** All eight findings were fixed before release. Under a wrapped name, the
  chosen line's id overlapped the next speaker because the fork's `Flex` measured a baseline-aligned
  row without its baseline shifts; the fork now measures where its children's baselines fall
  (plethu/xilem 6be20f3). A wrapped name has the same room above and below it as a one-line name,
  whether resting or on the control; the gallery shows the control hovered, pressed and with
  keyboard focus. A find result matched only by the speaker's id shows that id. Find rows shorten
  the file before the beat, since the beat is what tells them apart. The speaker picker highlights
  an id-only match and doesn't repeat a name that differs from its id only in case. The English
  wording for map cards and find rows is back in `recite-writer-app`. The Preview's "Reply" no
  longer goes through the speaker lookup. When a speaker name is too long for a map card, the card
  truncates it with an ellipsis while its accessible name keeps the whole name; new map and Localise
  stills show long names.
- **Maintainer feedback.** Signed off on 7 December with a request that long names wrap. On 12
  December, the maintainer chose to break an overlong word rather than set the speaker above the
  line, and declined to ship a version that broke ordinary words. After the regression review's
  fixes, the maintainer confirmed the sign-off on the same day.
- **Known limit.** Some places outside the script still show speaker ids: Localise's queue and the
  Source updates captions, which come from the catalogue's metadata. Find doesn't match display
  names, and two speakers with the same display name look the same outside the picker. These are
  tracked for a later release.
- **Accessibility evidence.** No regressions in the gallery's accessibility comparison. The speaker
  option that read "Mara, mara" now reads "Mara" because the id matches the name regardless of case;
  the visible id stays.
