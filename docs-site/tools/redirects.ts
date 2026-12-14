/** Pages that moved, each to its new place. */
export const redirects: Record<string, string> = {
  ...Object.fromEntries(
    ["dialogue-system-for-unity", "dialogue-manager", "dialogic", "clyde"].map((name) => [
      `/migration/${name}/`,
      `/migration/manual/#${name}`,
    ]),
  ),
  "/guides/alternatives/": "/#compare",
};
