import { text } from "../../content/messages.ts";
import { Message, Term } from "../Message.tsx";

const steps = [
  {
    title: text("landing.write.title"),
    body: (
      <Message
        name="landing.write.body"
        parts={{
          writer: (
            <Term
              id="define-writer"
              word={text("landing.writer")}
              definition={text("landing.writer.definition")}
            />
          ),
        }}
      />
    ),
    href: "/guides/authoring-loop/",
    label: text("landing.write.link"),
  },
  {
    title: text("landing.check.title"),
    body: text("landing.check.body"),
    href: "/guides/testing-dialogue/",
    label: text("landing.check.link"),
  },
  {
    title: text("landing.integrate.title"),
    body: (
      <Message
        name="landing.integrate.body"
        parts={{
          anything: (
            <a href="https://doc.rust-lang.org/rustc/platform-support.html#tier-3">
              {text("landing.integrate.anything")}
            </a>
          ),
        }}
      />
    ),
    href: "/adapters/",
    label: text("landing.integrate.link"),
  },
];

export function Workflow() {
  return (
    <section aria-labelledby="paths-heading">
      <h2 id="paths-heading">{text("landing.path.title")}</h2>
      <div class="workflow">
        {steps.map(({ title, body, href, label }) => (
          <div>
            <h3>{title}</h3>
            <p>{body}</p>
            <a href={href}>{label}</a>
          </div>
        ))}
      </div>
    </section>
  );
}
