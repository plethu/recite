import { text } from "../content/messages.ts";
import { Message, Term } from "./Message.tsx";
import { Playground, type PlaygroundProps } from "./Playground.tsx";
import { LandingHero, ReleaseNotice } from "./landing/Hero.tsx";
import type { Comparison } from "../../tools/content.ts";
import { IntegrationDiagram } from "./landing/IntegrationDiagram.tsx";
import { ToolComparison } from "./landing/ToolComparison.tsx";
import { Workflow } from "./landing/Workflow.tsx";

const links = [
  { href: "/getting-started/", title: text("landing.navigation.manual") },
  { href: "/reference/", title: text("landing.navigation.reference") },
  { href: "/migration/", title: text("landing.navigation.migration") },
  { href: "/guides/distribution/", title: text("landing.navigation.packages") },
  { href: "https://github.com/plethu/recite", title: text("landing.navigation.source") },
];

interface LandingProps {
  playground: PlaygroundProps;
  comparisons: Comparison[];
}

export function Landing({ playground, comparisons }: LandingProps) {
  return (
    <div class="recite-landing site-content" data-pagefind-body>
      <ReleaseNotice />
      <div class="sheet">
        <LandingHero source={playground.source} />
        <section aria-labelledby="scene-heading">
          <h2 id="scene-heading">{text("landing.scene.title")}</h2>
          <Playground {...playground} />
        </section>
        <Workflow />
        <IntegrationDiagram />
        <ToolComparison comparisons={comparisons} />
        <section class="origin" aria-labelledby="origin-heading">
          <h2 id="origin-heading">{text("landing.origin.title")}</h2>
          <p>{text("landing.origin")}</p>
          <p>
            <Message
              name="landing.open"
              parts={{
                licences: (
                  <Term
                    id="define-licences"
                    word={text("landing.licences")}
                    definition={
                      <Message
                        name="landing.licences.definition"
                        parts={{
                          osi: (
                            <a href="https://opensource.org/licenses">
                              {text("landing.licences.osi")}
                            </a>
                          ),
                          summary: (
                            <a href="https://choosealicense.com/licenses/">
                              {text("landing.licences.summary")}
                            </a>
                          ),
                        }}
                      />
                    }
                  />
                ),
                convivial: (
                  <Term
                    id="define-convivial"
                    word={text("landing.convivial")}
                    definition={
                      <Message
                        name="landing.convivial.definition"
                        parts={{
                          book: (
                            <a href="https://en.wikipedia.org/wiki/Tools_for_Conviviality">
                              {text("landing.convivial.book")}
                            </a>
                          ),
                        }}
                      />
                    }
                  />
                ),
              }}
            />
          </p>
        </section>
        <nav class="site-links" aria-label={text("landing.navigation.label")}>
          {links.map(({ href, title }) => (
            <a href={href}>{title}</a>
          ))}
        </nav>
      </div>
    </div>
  );
}
