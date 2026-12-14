import type { APIRoute } from "astro";
import source from "../../../../fixtures/recite/valid/landing-shop.recite?raw";

/** The playground's scene, for its download link. */
export const GET: APIRoute = () => new Response(source);
