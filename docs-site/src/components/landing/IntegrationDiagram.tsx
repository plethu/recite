import { text } from "../../content/messages.ts";

export function IntegrationDiagram() {
  return (
    <section class="integration-compare" aria-labelledby="boundary-heading">
      <div class="compare-head">
        <h2 id="boundary-heading">{text("landing.boundary.title")}</h2>
        <p class="compare-intro">{text("landing.boundary.intro")}</p>
      </div>
      <div class="compare-grid">
        <TypicalPlate />
        <RecitePlate />
      </div>
      <p class="compare-link">
        <a href="/guides/alternatives/">{text("landing.boundary.link")}</a>
      </p>
    </section>
  );
}

function TypicalPlate() {
  return (
    <figure class="plate plate-typical">
      <figcaption>
        <span class="plate-tag">{text("landing.boundary.typical.tag")}</span>
        <span class="plate-sub">{text("landing.boundary.typical.sub")}</span>
      </figcaption>
      <div class="plate-body">
        <div class="diag-node diag-node-dashed">
          <p class="diag-title-muted">No pre-engine contract</p>
          <p class="diag-detail">broken targets &amp; missing handlers surface in playtesting</p>
        </div>

        <div class="diag-v-connector" aria-hidden="true">
          <svg viewBox="0 0 24 28" width="24" height="28">
            <path d="M 12 0 L 12 22" class="edge-muted" />
            <path d="M 7 18 L 12 26 L 17 18 z" class="arrow-muted" />
          </svg>
        </div>

        <div class="diag-node diag-node-muted">
          <p class="diag-title">Dialogue script</p>
          <p class="diag-detail">owns variables · calls engine functions · runs inline code</p>
        </div>

        <div class="diag-tangled">
          <svg
            class="diag-tangled-svg"
            viewBox="0 0 420 112"
            preserveAspectRatio="none"
            aria-hidden="true"
          >
            <path d="M 76 10 C 76 56, 344 56, 344 102" class="edge-tangled edge-tangled-a" />
            <path d="M 70 14 L 76 4 L 82 14 z" class="arrow-muted" />
            <path d="M 338 98 L 344 108 L 350 98 z" class="arrow-muted" />
            <path d="M 344 10 C 344 56, 76 56, 76 102" class="edge-tangled edge-tangled-b" />
            <path d="M 338 14 L 344 4 L 350 14 z" class="arrow-muted" />
            <path d="M 70 98 L 76 108 L 82 98 z" class="arrow-muted" />
            <path d="M 210 10 L 210 102" class="edge-tangled edge-tangled-c" />
            <path d="M 204 14 L 210 4 L 216 14 z" class="arrow-muted" />
            <path d="M 204 98 L 210 108 L 216 98 z" class="arrow-muted" />
          </svg>
          <ul class="diag-tangled-chips">
            <li class="diag-chip diag-chip-muted">mutates globals</li>
            <li class="diag-chip diag-chip-muted">triggers UI &amp; audio</li>
            <li class="diag-chip diag-chip-muted">untyped engine calls</li>
          </ul>
        </div>

        <div class="diag-node diag-node-muted">
          <p class="diag-title">Game engine</p>
          <p class="diag-detail">state · UI · audio · inventory · saves (coupled to script)</p>
        </div>
      </div>
    </figure>
  );
}

function RecitePlate() {
  return (
    <figure class="plate plate-recite">
      <span class="plate-halftone" aria-hidden="true" />
      <figcaption>
        <span class="plate-tag">{text("landing.boundary.recite.tag")}</span>
        <span class="plate-sub">{text("landing.boundary.recite.sub")}</span>
      </figcaption>
      <div class="plate-body">
        <div class="diag-ci-row">
          <div class="diag-node diag-node-well">
            <p class="diag-mono-plum">.recite</p>
            <p class="diag-detail">+ schema.json</p>
          </div>

          <span class="diag-h-arrow" aria-hidden="true">
            <svg viewBox="0 0 28 16" width="28" height="16">
              <path d="M 0 8 L 21 8" class="edge-teal-static" />
              <path d="M 0 8 L 20 8" class="edge-teal-flow" />
              <path d="M 18 3 L 27 8 L 18 13 z" class="arrow-teal" />
            </svg>
          </span>

          <div class="diag-node diag-node-stamp">
            <p class="diag-title-plum">CI &amp; compiler</p>
            <p class="diag-detail-ink">schema · IDs · PO · fixtures · saves</p>
          </div>

          <span class="diag-h-arrow" aria-hidden="true">
            <svg viewBox="0 0 28 16" width="28" height="16">
              <path d="M 0 8 L 21 8" class="edge-teal-static" />
              <path d="M 0 8 L 20 8" class="edge-teal-flow" />
              <path d="M 18 3 L 27 8 L 18 13 z" class="arrow-teal" />
            </svg>
          </span>

          <div class="diag-node diag-node-asset">
            <p class="diag-mono-ink">.recitec</p>
            <p class="diag-mono-teal">checked</p>
          </div>
        </div>

        <div class="diag-v-connector diag-v-right" aria-hidden="true">
          <svg viewBox="0 0 24 28" width="24" height="28">
            <path d="M 12 0 L 12 21" class="edge-teal-static" />
            <path d="M 12 0 L 12 20" class="edge-teal-flow" />
            <path d="M 7 18 L 12 27 L 17 18 z" class="arrow-teal" />
          </svg>
        </div>

        <div class="diag-node diag-node-stamp">
          <p class="diag-title-plum">Recite runtime</p>
          <p class="diag-detail">pure deterministic traversal · zero game state</p>
        </div>

        <div class="diag-lanes">
          <div class="diag-lane">
            <svg
              class="diag-lane-arrow"
              viewBox="0 0 20 68"
              width="20"
              height="68"
              aria-hidden="true"
            >
              <path d="M 10 68 L 10 10" class="edge-plum-static" />
              <path d="M 10 68 L 10 11" class="edge-plum-flow" />
              <path d="M 5 13 L 10 3 L 15 13 z" class="arrow-plum" />
            </svg>
            <span class="diag-chip diag-chip-plum">condition values · choice ID</span>
          </div>

          <div class="diag-lane">
            <span class="diag-chip diag-chip-teal">lines · choices · effects · save</span>
            <svg
              class="diag-lane-arrow"
              viewBox="0 0 20 68"
              width="20"
              height="68"
              aria-hidden="true"
            >
              <path d="M 10 0 L 10 58" class="edge-teal-static" />
              <path d="M 10 0 L 10 57" class="edge-teal-flow" />
              <path d="M 5 55 L 10 65 L 15 55 z" class="arrow-teal" />
            </svg>
          </div>
        </div>

        <div class="diag-node diag-node-game">
          <p class="diag-title">Your game</p>
          <p class="diag-detail">Bevy · Godot · Unity · Rust · C — state, UI, effects, saves</p>
        </div>
      </div>
    </figure>
  );
}
