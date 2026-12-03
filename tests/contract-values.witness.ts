import { Ajv2020 } from "ajv/dist/2020.js";
import type { z } from "zod";
import { ConfigList } from "./contract-array.zod.js";
import { ValueControls } from "./contract-controls.zod.js";
import { ConfigurationNames } from "./contract-values.zod.js";
import publishedRecord from "./footprint-configuration-names.result.json" with { type: "json" };
import publishedSchema from "./footprint-configuration-names.schema.json" with { type: "json" };

function equal(actual: unknown, expected: unknown, reason = "Unexpected result"): void {
  if (actual !== expected) throw new Error(`${reason}: expected ${String(expected)}, got ${String(actual)}`);
}

function orderedJsonValue(value: unknown): unknown {
  if (Array.isArray(value)) return value.map(orderedJsonValue);
  if (value === null || typeof value !== "object") return value;
  return Object.fromEntries(Object.entries(value).sort(([left], [right]) => left.localeCompare(right))
    .map(([key, entry]) => [key, orderedJsonValue(entry)]));
}

function sameJson(actual: unknown, expected: unknown, reason: string): void {
  equal(JSON.stringify(orderedJsonValue(actual)), JSON.stringify(orderedJsonValue(expected)), reason);
}

interface ExpectedConfiguration {
  range: string;
  base_commit: string | null;
  head_commit: string | null;
  names: {
    name: string;
    kind: "environment" | "flag";
    novelty: "new" | "unconfirmed";
    reads: { path: string; line: number }[];
    mentions: { status: "available" | "partial" | "unavailable"; files: string[] };
  }[];
  limitations: { stage: "added" | "base" | "mentions"; reason: string; path?: string | undefined }[];
  markdown?: string | undefined;
}

interface ExpectedControls {
  enabled: boolean;
  mode: "clean";
  exact: -65536;
  stable: false;
  text: string;
  share: number;
  items: (boolean | null)[];
}

type Equal<X, Y> = (<T>() => T extends X ? 1 : 2) extends
  (<T>() => T extends Y ? 1 : 2) ? true : false;
type Expect<T extends true> = T;
export type ConfigurationCheck = Expect<Equal<z.infer<typeof ConfigurationNames>, ExpectedConfiguration>>;
export type ListCheck = Expect<Equal<z.infer<typeof ConfigList>, ExpectedConfiguration[]>>;
export type ControlsCheck = Expect<Equal<z.infer<typeof ValueControls>, ExpectedControls>>;

interface RecordFixture {
  event: string;
  t: number;
  seq: number;
  run: string;
  digest: string;
  _schema: { id: string; version: string };
  range: string;
  base_commit?: string | null;
  head_commit?: string | null;
  names: ExpectedConfiguration["names"];
  limitations: ExpectedConfiguration["limitations"];
  markdown?: string | null;
}

function payload(record: RecordFixture) {
  const { event, t, seq, run, digest, _schema, ...result } = record;
  return result;
}

const ajv = new Ajv2020({ strict: false, unicodeRegExp: true });
const reference = ajv.compile(publishedSchema);
const cases: [label: string, accepted: boolean, change: (record: RecordFixture) => void][] = [
  ["real CLI result", true, () => {}],
  ["explicit empty Markdown", true, (record) => { record.markdown = ""; }],
  ["optional Markdown excludes null", false, (record) => { record.markdown = null; }],
  ["nullable base may be null", true, (record) => { record.base_commit = null; }],
  ["nullable base must be present", false, (record) => { delete record.base_commit; }],
  ["uppercase commit rejected", false, (record) => { record.base_commit = "A".repeat(40); }],
  ["anchored commit rejects a newline", false, (record) => { record.base_commit = "a".repeat(40) + "\n"; }],
  ["valid SHA-256 commit", true, (record) => { record.base_commit = "a".repeat(64); }],
  ["required text must be nonempty", false, (record) => { record.range = ""; }],
  ["nonempty reads required", false, (record) => { record.names[0]!.reads = []; }],
  ["enum rejects unknown values", false, (record) => {
    Object.assign(record.names[0]!, { kind: "unrecognized" });
  }],
  ["whole line at 2^31", true, (record) => { record.names[0]!.reads[0]!.line = 2 ** 31; }],
  ["whole line at 2^53", true, (record) => { record.names[0]!.reads[0]!.line = 2 ** 53; }],
  ["line below minimum", false, (record) => { record.names[0]!.reads[0]!.line = 0; }],
  ["fractional line", false, (record) => { record.names[0]!.reads[0]!.line = 1.25; }],
  ["omitted limitation path", true, (record) => { record.limitations = [{ stage: "base", reason: "fixture" }]; }],
  ["closed nested object", false, (record) => { Object.assign(record.names[0]!, { extra: "fixture" }); }],
];
for (const [label, expected, mutate] of cases) {
  const record: RecordFixture = structuredClone(publishedRecord) as RecordFixture;
  mutate(record);
  const value = payload(record);
  const generated = ConfigurationNames.safeParse(value);
  equal(reference(record), expected, `Published Configuration Names: ${label}`);
  equal(generated.success, expected, `Generated Configuration Names: ${label}`);
  if (generated.success) sameJson(generated.data, value, `Value stays intact: ${label}`);
}

const controlSchema = ajv.compile({
  type: "object",
  additionalProperties: false,
  required: ["enabled", "mode", "exact", "stable", "text", "share", "items"],
  properties: {
    enabled: { type: "boolean" },
    mode: { const: "clean" },
    exact: { const: -65536 },
    stable: { const: false },
    text: { type: "string", pattern: "(?:🧳|[éÉ])", minLength: 2, maxLength: 2 },
    share: { type: "number", minimum: -0.25, maximum: 1.5 },
    items: { type: "array", minItems: 1, maxItems: 2, items: { type: ["boolean", "null"] } },
  },
});
const base = { enabled: true, mode: "clean", exact: -65536, stable: false, text: "🧳é", share: 1.5, items: [true, null] };
const controls: [string, object, boolean][] = [
  ["two code points spanning three UTF-16 units and an inclusive fractional maximum", {}, true],
  ["one code point spanning two UTF-16 units", { text: "🧳" }, false],
  ["case-insensitive text pattern", { text: "Éx" }, true],
  ["two code points with no regex match", { text: "AB" }, false],
  ["three code points", { text: "🧳éx" }, false],
  ["inclusive fractional minimum", { share: -0.25 }, true],
  ["fraction above maximum", { share: 1.50001 }, false],
  ["fraction below minimum", { share: -0.25001 }, false],
  ["empty array", { items: [] }, false],
  ["oversized array", { items: [false, false, true] }, false],
  ["invalid element", { items: ["true"] }, false],
  ["invalid number literal", { exact: 65536 }, false],
  ["invalid Boolean literal", { stable: true }, false],
  ["invalid string literal", { mode: "unavailable" }, false],
  ["invalid Boolean", { enabled: "true" }, false],
];
for (const [label, change, expected] of controls) {
  const value = { ...base, ...change };
  const generated = ValueControls.safeParse(value);
  equal(controlSchema(value), expected, `Reference control: ${label}`);
  equal(generated.success, expected, `Generated control: ${label}`);
  if (generated.success) sameJson(generated.data, value, `Control stays intact: ${label}`);
}
const configuration = payload(publishedRecord as RecordFixture);
sameJson(ConfigList.parse([configuration]), [configuration], "List of nested closed objects");
equal(ConfigList.safeParse([{ ...configuration, undeclared: 1 }]).success, false);
equal(ConfigList.safeParse([configuration, configuration]).success, false);
