import type { APIRoute, GetStaticPaths } from "astro";
import { playgroundExamples } from "../../../content/examples.ts";

/** Each playground example's files, for its download links. */
export const getStaticPaths = (async () =>
  (await playgroundExamples()).flatMap(({ id, files }) =>
    files.map(({ name, text }) => ({ params: { example: id, file: name }, props: { text } })),
  )) satisfies GetStaticPaths;

export const GET: APIRoute = ({ props }) => new Response(props.text as string);
