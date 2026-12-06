import { text } from "../../content/messages.ts";

const example =
  ":: stall default speaker=bram\n\n> @pitch\n  Twelve silver for the compass.\n  Points north most days.\n  Tuesdays, it points at the pier.\n\n> speaker=pip @pip_comment\n  He dropped it off the pier\n  last Tuesday.\n\n? @haggle\n  Eight silver, given the dip.\n  -> haggle";

export function LandingHero() {
  return (
    <div class="hero">
      <div>
        <h1 id="_top" data-pagefind-meta="title" tabindex={-1} data-print={text("landing.title")}>
          {text("landing.title")}
        </h1>
        <p class="actions">
          <a class="primary" href="/getting-started/first-scene/">
            {text("landing.action.firstScene")}
          </a>
          <a href="#scene-heading">{text("landing.scene.title")}</a>
          <a href="/reference/source-format/">{text("landing.action.sourceFormat")}</a>
        </p>
      </div>
      <figure class="scene-leaf">
        <span class="halftone" aria-hidden="true" />
        <figcaption>shop.recite</figcaption>
        <pre>{example}</pre>
      </figure>
    </div>
  );
}

// Notices are errata slips; this one sits on the desk above the landing sheet, as Writer's
// banners sit at the top of the sheet they concern.
export function ReleaseNotice() {
  return (
    <aside class="errata" aria-labelledby="release-heading">
      <p class="release">
        <strong class="lead-in" id="release-heading">
          {text("landing.release.label")}
        </strong>{" "}
        {text("landing.release")}
      </p>
      <p class="release-links">
        <a href="/getting-started/install/">{text("landing.release.install")}</a>
        <a href="/reference/support/">{text("landing.release.support")}</a>
      </p>
    </aside>
  );
}
