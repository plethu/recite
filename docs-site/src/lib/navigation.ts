import { getCollection } from "astro:content";
import { text } from "../content/messages.ts";

export interface NavigationLink {
  title: string;
  url: string;
}

/** A top-level content folder: its index page when it has one, and its pages for the sidebar. */
export interface Section {
  title: string;
  url?: string;
  links: NavigationLink[];
}

/** Top-level modes, as in Writer's tab row. Learn owns every manual section outside Reference. */
export const modes = [
  {
    href: "/getting-started/",
    title: text("navigation.learn"),
    sections: ["/getting-started/", "/guides/", "/examples/", "/migration/", "/adapters/"],
  },
  { href: "/showcase/", title: text("navigation.showcase"), sections: ["/showcase/"] },
  { href: "/reference/", title: text("navigation.reference"), sections: ["/reference/"] },
];

export function modeFor(url: string) {
  return modes.find(({ sections }) => sections.some((section) => url.startsWith(section)));
}

export const urlOf = (id: string) => `/${id}/`;

function segmentOf(url: string) {
  return url.split("/")[1] ?? "";
}

/** The documents in file order, each with its folder's section. */
export async function documents() {
  const path = (entry: { id: string; filePath?: string }) => entry.filePath ?? entry.id;
  const entries = (await getCollection("docs")).sort((a, b) => (path(a) < path(b) ? -1 : 1));
  const sections = sectionsOf(
    entries.map(({ id, data }) => ({ title: data.title, url: urlOf(id) })),
  );
  return entries.map((entry) => ({ entry, section: sections[segmentOf(urlOf(entry.id))]! }));
}

// Each folder's pages in file order, its index first; a folder without an index is titled from
// its name.
function sectionsOf(links: NavigationLink[]) {
  const sections: Record<string, Section> = {};
  for (const { title, url } of links) {
    const segment = segmentOf(url);
    const words = segment.replaceAll("-", " ");
    const section = (sections[segment] ??= {
      title: words.charAt(0).toUpperCase() + words.slice(1),
      links: [],
    });
    if (url === `/${segment}/`) {
      Object.assign(section, { title, url });
      section.links.unshift({ title, url });
    } else section.links.push({ title, url });
  }
  return sections;
}
