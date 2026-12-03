import type { z } from "zod";
import { CompoundContract } from "./compound-contract.zod.js";
import { checkedAjv } from "./contract-formats.js";

const integer = { type: "integer", minimum: 0 };
const text = { type: "string", minLength: 1 };

const reference = checkedAjv().compile({
  type: "object",
  additionalProperties: false,
  required: ["overlap", "hunk", "checkpoint", "url", "observed_at", "fingerprints", "exclusive", "intersection"],
  properties: {
    overlap: {
      type: "object", additionalProperties: false, required: ["available"],
      properties: {
        available: { type: "boolean" },
        reason: text,
        stack: { type: "array", minItems: 1, uniqueItems: true, items: { $ref: "#/$defs/stackEntry" } },
      },
      allOf: [
        {
          if: { properties: { available: { const: false } }, required: ["available"] },
          then: { required: ["reason"], properties: { stack: false } },
          else: { required: ["stack"] },
        },
        { not: { required: ["reason", "stack"] } },
      ],
    },
    lexical: {
      type: "object", additionalProperties: false,
      properties: { available: { type: "boolean" }, files_scanned: integer },
      if: { properties: { available: { const: true } }, required: ["available"] },
      then: { required: ["files_scanned"] },
    },
    hunk: {
      type: "object", additionalProperties: false, properties: { path: text, lexical: text },
      anyOf: [{ required: ["path"] }, { required: ["lexical"] }],
    },
    checkpoint: {
      oneOf: [
        {
          type: "object", additionalProperties: false, required: ["status", "commit"],
          properties: { status: { const: "clean" }, commit: text },
        },
        {
          type: "object", additionalProperties: false, required: ["status", "files"],
          properties: { status: { const: "conflicted" }, files: integer },
        },
        {
          type: "object", additionalProperties: false, required: ["status", "reason"],
          properties: { status: { const: "unavailable" }, reason: text },
        },
      ],
    },
    url: { type: "string", format: "uri" },
    observed_at: { type: "string", format: "date-time" },
    fingerprints: { type: "array", uniqueItems: true, items: { $ref: "#/$defs/payload" } },
    exclusive: { oneOf: [{ type: "string" }, { const: "ambiguous" }] },
    intersection: {
      allOf: [
        { type: "object", required: ["left"], properties: { left: integer } },
        { type: "object", required: ["right"], properties: { right: text } },
      ],
    },
    closed_intersection: {
      allOf: [
        { type: "object", additionalProperties: false, required: ["left"], properties: { left: integer } },
        { type: "object", additionalProperties: false, required: ["right"], properties: { right: text } },
      ],
    },
    gated: {
      type: "object", additionalProperties: false,
      properties: { enabled: { type: "boolean" }, message: text },
      if: { properties: { enabled: { const: true } } },
      then: { required: ["message"] },
    },
    guard: {
      type: "object", additionalProperties: false, properties: { left: text, right: text },
      oneOf: [{ required: ["left"] }, { required: ["right"] }],
    },
    policy: { type: "string", not: { const: "blocked" } },
    exclusive_nullable_branches: {
      oneOf: [{ type: ["string", "null"] }, { type: ["boolean", "null"] }],
    },
    deep: {
      type: "array", uniqueItems: true,
      items: { anyOf: [{ type: "object" }, { type: "array", items: { type: ["string", "null"] } }] },
    },
  },
  $defs: {
    payload: { anyOf: [{ type: "string" }, integer] },
    stackEntry: {
      type: "object", additionalProperties: false, required: ["kind", "payload"],
      properties: { kind: { enum: ["text", "number"] }, payload: { $ref: "#/$defs/payload" } },
    },
  },
});

type Parse = z.infer<typeof CompoundContract>;
type ExpectTrue<T extends true> = T;
type TypeEqual<X, Y> = (<T>() => T extends X ? 1 : 2) extends
  (<T>() => T extends Y ? 1 : 2) ? true : false;

export type Checkpoints = ExpectTrue<TypeEqual<Parse["checkpoint"],
  { status: "clean"; commit: string } | { status: "conflicted"; files: number } |
  { status: "unavailable"; reason: string }>>;
export type Stack = ExpectTrue<TypeEqual<NonNullable<Parse["overlap"]["stack"]>,
  { kind: "text" | "number"; payload: string | number }[]>>;
export type Fingerprints = ExpectTrue<TypeEqual<Parse["fingerprints"], (number | string)[]>>;
export type Uri = ExpectTrue<TypeEqual<Parse["url"], string>>;
export type CoreConjunctionFields = ExpectTrue<TypeEqual<
  Pick<Parse["intersection"], "left" | "right">, { left: number; right: string }>>;

const base = {
  overlap: { available: false, reason: "untested" },
  hunk: { path: "src/main.ts" },
  checkpoint: { status: "clean", commit: "candidate" },
  url: "https://example.test/a?b=c",
  observed_at: "2026-12-03T18:00:00Z",
  fingerprints: ["2", 2],
  exclusive: "resolved",
  intersection: { left: 1, right: "item", extra: { nested: [true, 0, null] } },
};

const cases: [string, Record<string, unknown>, boolean][] = [
  ["valid unavailable record retains data", {}, true],
  ["unavailable needs reason", { overlap: { available: false } }, false],
  ["unavailable forbids stack", { overlap: { available: false, reason: "offline", stack: [{ kind: "text", payload: "a" }] } }, false],
  ["available needs stack", { overlap: { available: true } }, false],
  ["available valid unique stack", { overlap: { available: true, stack: [{ kind: "text", payload: "a" }, { payload: 7, kind: "number" }] } }, true],
  ["reordered object keys still duplicate", { overlap: { available: true, stack: [{ kind: "text", payload: "a" }, { payload: "a", kind: "text" }] } }, false],
  ["named schema rejects wrong field", { overlap: { available: true, stack: [{ kind: "number", payload: true }] } }, false],
  ["lexical input may be absent", {}, true],
  ["lexical trigger must be present", { lexical: {} }, true],
  ["false lexical flag needs no count", { lexical: { available: false } }, true],
  ["available lexical scan requires count", { lexical: { available: true } }, false],
  ["zero available lexical count", { lexical: { available: true, files_scanned: 0 } }, true],
  ["lexical closed object", { lexical: { available: true, files_scanned: 0, extra: "no" } }, false],
  ["persisted accepts two evidence branches", { hunk: { path: "src/main.ts", lexical: "item" } }, true],
  ["persisted accepts lexical branch only", { hunk: { lexical: "item" } }, true],
  ["persisted needs evidence", { hunk: {} }, false],
  ["checkpoint selects conflicted details", { checkpoint: { status: "conflicted", files: 1 } }, true],
  ["checkpoint literal mismatches details", { checkpoint: { status: "clean", files: 1 } }, false],
  ["checkpoint branch rejects unrelated details", { checkpoint: { status: "clean", commit: "base", files: 1 } }, false],
  ["absolute non-HTTP URI", { url: "mailto:team@example.test" }, true],
  ["relative reference is not a URI", { url: "/path" }, false],
  ["URI rejects spaces", { url: "https://example.test/a b" }, false],
  ["offset and fraction accepted", { observed_at: "2026-12-03T18:00:00.123+05:30" }, true],
  ["pinned AJV date-time accepts the out-of-range leap-second local hour", { observed_at: "2026-12-03T24:59:60+01:00" }, true],
  ["missing offset rejected", { observed_at: "2026-12-03T18:00:00" }, false],
  ["non-leap-year date rejected", { observed_at: "2026-02-29T18:00:00Z" }, false],
  ["duplicate primitive string", { fingerprints: ["item", "item"] }, false],
  ["positive and negative zero match as JSON numbers", { fingerprints: [0, -0] }, false],
  ["two shape union members accept", { exclusive: "ambiguous" }, false],
  ["scalar needs compatible union branch", { exclusive: 23 }, false],
  ["conjunction requires second branch", { intersection: { left: 1 } }, false],
  ["a closed conjunction must pass both branches independently", { closed_intersection: { left: 1, right: "item" } }, false],
  ["optional conditional trigger vacuously matches", { gated: {} }, false],
  ["present false trigger selects else", { gated: { enabled: false } }, true],
  ["exclusive predicate accepts one field", { guard: { left: "one" } }, true],
  ["exclusive predicate rejects two fields", { guard: { left: "one", right: "two" } }, false],
  ["schema predicate rejects forbidden literal", { policy: "blocked" }, false],
  ["schema predicate accepts the other string", { policy: "open" }, true],
  ["exclusive nullable branches accept strings", { exclusive_nullable_branches: "label" }, true],
  ["exclusive nullable branches accept booleans", { exclusive_nullable_branches: false }, true],
  ["exclusive nullable branches reject null in both alternatives", { exclusive_nullable_branches: null }, false],
  ["nested object key order is irrelevant", { deep: [{ checked: { a: 1, b: 2 } }, { checked: { b: 2, a: 1 } }] }, false],
  ["array element order is significant", { deep: [["a", null], [null, "a"]] }, true],
  ["a shape-discarded property stays in accepted input", { deep: [JSON.parse('{"__proto__": {"flag": 1}}')] }, true],
];

for (const [label, updates, expected] of cases) {
  const input = { ...base, ...updates };
  const actual = CompoundContract.safeParse(input);
  if (reference(input) !== expected || actual.success !== expected) {
    throw new Error(`${label}: expected ${expected}, generated ${actual.success}, reference diagnostics ${JSON.stringify(reference.errors)}`);
  }
  if (actual.success && JSON.stringify(actual.data) !== JSON.stringify(input)) {
    throw new Error(`${label}: the generated validator changed the payload`);
  }
}
