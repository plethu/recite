import Ajv2020 from "ajv/dist/2020.js";
import { readdir, readFile } from "node:fs/promises";
import { dirname, join } from "node:path";
import { fileURLToPath } from "node:url";

const repoRoot = process.argv[2] ?? join(dirname(fileURLToPath(import.meta.url)), "..", "..");
const schema = JSON.parse(
  await readFile(join(repoRoot, "schemas/recite-schema-manifest-v1.schema.json"), "utf8"),
);
const ajv = new Ajv2020({ allErrors: true, strict: true, allowUnionTypes: true });
const validate = ajv.compile(schema);

async function documents(directory) {
  return (await readdir(directory)).filter((name) => name.endsWith(".json")).sort();
}

for (const name of await documents(join(repoRoot, "fixtures/schema/valid"))) {
  const document = JSON.parse(
    await readFile(join(repoRoot, "fixtures/schema/valid", name), "utf8"),
  );
  if (!validate(document)) {
    throw new Error(`valid fixture rejected: ${name}\n${ajv.errorsText(validate.errors)}`);
  }
}

const shapeInvalid = [
  "array_type_reference.json",
  "contextual_missing_context.json",
  "invalid_export_version.json",
  "legacy_string_origin.json",
  "malformed_shape.json",
  "malformed_provenance.json",
  "unnamespaced_provenance_field.json",
  "unknown_top_level_producer_field.json",
  "unsupported_version.json",
];
for (const name of shapeInvalid) {
  const document = JSON.parse(
    await readFile(join(repoRoot, "fixtures/schema/invalid", name), "utf8"),
  );
  if (validate(document)) throw new Error(`shape-invalid fixture accepted: ${name}`);
}
console.log(
  `JSON Schema validated ${
    (await documents(join(repoRoot, "fixtures/schema/valid"))).length
  } valid and ${shapeInvalid.length} shape-invalid fixtures`,
);

const dialogue = JSON.parse(
  await readFile(join(repoRoot, "schemas/recite-dialogue-v1.schema.json"), "utf8"),
);
const validateDialogue = ajv.compile(dialogue);
// The export of a project with every construct, which a Rust test keeps current.
const snapshot = await readFile(
  join(repoRoot, "crates/recite-import/tests/snapshots/integration__export__json_project.snap"),
  "utf8",
);
const heading = "--- harbour.json\n";
const exported = JSON.parse(snapshot.slice(snapshot.indexOf(heading) + heading.length));
if (!validateDialogue(exported)) {
  throw new Error(`exported dialogue rejected\n${ajv.errorsText(validateDialogue.errors)}`);
}
console.log("JSON Schema validated the exported dialogue");
