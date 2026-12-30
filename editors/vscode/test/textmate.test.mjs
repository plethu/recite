import assert from "node:assert/strict";
import { readFile } from "node:fs/promises";
import path from "node:path";
import { test } from "bun:test";
import { fileURLToPath } from "node:url";
import oniguruma from "vscode-oniguruma";
import textmate from "vscode-textmate";

const { Registry, INITIAL, parseRawGrammar } = textmate;
const { OnigScanner, OnigString, loadWASM } = oniguruma;
const packageRoot = path.resolve(path.dirname(fileURLToPath(import.meta.url)), "..");
const repositoryRoot = path.resolve(packageRoot, "..", "..");

const grammarSource = await readFile(
  path.join(packageRoot, "syntaxes", "recite.tmLanguage.json"),
  "utf8",
);
const fixtureManifest = JSON.parse(
  await readFile(path.join(repositoryRoot, "fixtures/editor-parity/textmate.json"), "utf8"),
);
const snapshots = JSON.parse(
  await readFile(path.join(repositoryRoot, fixtureManifest.token_snapshots), "utf8"),
);
const hostileSource = await readFile(
  path.join(repositoryRoot, fixtureManifest.hostile_fixture),
  "utf8",
);
const shared = JSON.parse(
  await readFile(path.join(repositoryRoot, "fixtures/editor-parity/names.json"), "utf8"),
);
const wasm = await readFile(
  path.join(packageRoot, "node_modules/vscode-oniguruma/release/onig.wasm"),
);
await loadWASM(wasm);

const registry = new Registry({
  onigLib: Promise.resolve({
    createOnigScanner: (patterns) => new OnigScanner(patterns),
    createOnigString: (source) => new OnigString(source),
  }),
  loadGrammar: async (scopeName) =>
    scopeName === "source.recite" ? parseRawGrammar(grammarSource, "recite.tmLanguage.json") : null,
});
const grammar = await registry.loadGrammar("source.recite");
assert.ok(grammar, "the pinned tokenizer must load the Recite grammar");

test("checked-in TextMate snapshots execute the pinned tokenizer", () => {
  const fixtureLines = hostileSource.trimEnd().split("\n");
  const snapshotSources = snapshots.cases.map(({ source }) => source);
  assert.deepEqual(fixtureLines, snapshotSources.slice(1));

  for (const { id, source, tokens: expected } of snapshots.cases) {
    assert.deepEqual(tokenize(source), expected, `${id} token snapshot changed`);
  }
});

test("canonical, malformed, and incomplete fixtures remain tokenizable", async () => {
  const paths = [...fixtureManifest.canonical_fixtures, fixtureManifest.incomplete_fixture];
  for (const relative of paths) {
    const source = await readFile(path.join(repositoryRoot, relative), "utf8");
    assert.doesNotThrow(() => tokenize(source), relative);
  }
});

test("names in any script are highlighted whole", () => {
  for (const name of shared.names) {
    assert.deepEqual(scoped(`:if ${name}()`, "support.function"), [name]);
    assert.deepEqual(scoped(`  Hello, {${name}}.`, "variable.other.placeholder"), [name]);
  }
  for (const tag of shared.tags) {
    assert.deepEqual(scoped(`  [${tag}]Wait[/${tag}].`, "entity.name.tag"), [tag, tag]);
  }
  for (const text of shared.text) {
    assert.deepEqual(scoped(`  He wrote ${text}.`, "entity.name.tag"), [], text);
  }
});

function scoped(source, scope) {
  return tokenize(source)
    .filter(([, scopes]) => scopes.some((name) => name.startsWith(scope)))
    .map(([text]) => text);
}

function tokenize(source) {
  let state = INITIAL;
  const result = [];
  for (const line of source.replace(/\r\n?/g, "\n").split("\n")) {
    const lineResult = grammar.tokenizeLine(line, state);
    result.push(
      lineResult.tokens.map((token, index) => [
        line.slice(token.startIndex, lineResult.tokens[index + 1]?.startIndex ?? line.length),
        token.scopes,
      ]),
    );
    state = lineResult.ruleStack;
  }
  return source.includes("\n") ? result : result[0];
}

test("condition operators stay distinct from calls, arguments, prose and effects", () => {
  const logical = "keyword.operator.logical.recite";
  for (const value of ['"foo(!&&||)"', '"a=b||c"']) {
    const quoted = `:if asked(${value})&&ok()`;
    assert.deepEqual(scoped(quoted, "string.quoted.double"), [value]);
    assert.deepEqual(scoped(quoted, logical), ["&&"]);
    assert.deepEqual(scoped(quoted, "support.function"), ["asked", "ok"]);
  }
  const condition = ':if !asked(and="!&&||")&&(knows() or curious())';
  assert.deepEqual(scoped(condition, logical), ["!", "&&", "or"]);
  assert.deepEqual(scoped(condition, "support.function"), ["asked", "knows", "curious"]);
  assert.deepEqual(scoped(condition, "variable.parameter"), ["and"]);
  assert.deepEqual(scoped(":if !not-ready()&&or.else()", "support.function"), [
    "not-ready",
    "or.else",
  ]);
  assert.deepEqual(scoped(condition, "string.quoted.double"), ['"!&&||"']);
  assert.deepEqual(scoped("? requires=(!asked()||not(knows())) @rthh7ab", logical), [
    "!",
    "||",
    "not",
  ]);
  for (const source of [
    '! immediate sound("!&&||")',
    '> note="!&&||" @ffee6p8',
    "  Punctuation ! && || in prose.",
    "# Punctuation ! && || in a comment.",
  ]) {
    assert.deepEqual(scoped(source, logical), [], source);
  }
});
