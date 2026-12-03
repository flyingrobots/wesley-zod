import { Ajv2020 } from "ajv/dist/2020.js";
import type { z } from "zod";
import { ConfigValue } from "./recursive-contract.zod.js";
import { ConfigValue as UnrestrictedConfigValue } from "./recursive-unrestricted.zod.js";
import type { Value } from "./recursive-contract.types.js";
import type { Value as UnrestrictedValue } from "./recursive-unrestricted.types.js";

type Equal<X, Y> = (<T>() => T extends X ? 1 : 2) extends
  (<T>() => T extends Y ? 1 : 2) ? true : false;
type Expect<T extends true> = T;
export type RecursiveTypeCheck = Expect<Equal<z.infer<typeof ConfigValue>, Value>>;
export type UnrestrictedTypeCheck = Expect<Equal<z.infer<typeof UnrestrictedConfigValue>, UnrestrictedValue>>;

const ref = { $ref: "#/$defs/Value" };
const closed = (properties: object, required: string[]) => ({
  type: "object", properties, required, additionalProperties: false,
});
const reference = (leaf: object | true) => new Ajv2020({ strict: false, allErrors: true }).compile({
  ...ref,
  $defs: {
    Value: {
      oneOf: [
        closed({ kind: { const: "value" }, value: leaf }, ["kind", "value"]),
        closed({ kind: { const: "mapping" }, entries: { type: "array", items: { $ref: "#/$defs/Entry" } } }, ["kind", "entries"]),
        closed({ kind: { const: "sequence" }, items: { type: "array", items: ref } }, ["kind", "items"]),
      ],
    },
    Entry: closed({ key: { type: "string" }, value: ref }, ["key", "value"]),
  },
});

type Case = [string, object, boolean];
const cases: Case[] = [
  ["string leaf", { kind: "value", value: "root" }, true],
  ["empty recursive container", { kind: "sequence", items: [] }, true],
  ["mixed finite recursion", {
    kind: "mapping",
    entries: [{ key: "outer", value: { kind: "sequence", items: [
      { kind: "mapping", entries: [{ key: "inner", value: { kind: "value", value: "leaf" } }] },
    ] } }],
  }, true],
  ["missing deepest field", {
    kind: "mapping",
    entries: [{ key: "outer", value: { kind: "sequence", items: [{ kind: "value" }] } }],
  }, false],
  ["wrong deepest field", {
    kind: "sequence",
    items: [{ kind: "mapping", entries: [{ key: "inner", value: { kind: "value", value: 10 } }] }],
  }, false],
  ["closed branch rejects an extra field", {
    kind: "sequence", items: [{ kind: "value", value: "leaf", extra: true }],
  }, false],
];
function exercise(validator: z.ZodType, check: ReturnType<typeof reference>, cases: Case[]): void {
  for (const [label, value, expected] of cases) {
    const actual = validator.safeParse(value);
    if (check(value) !== expected || actual.success !== expected) {
      throw new Error(`${label}: expected ${expected}, generated ${actual.success}, oracle ${JSON.stringify(check.errors)}`);
    }
    if (actual.success && JSON.stringify(actual.data) !== JSON.stringify(value)) {
      throw new Error(`${label}: validation changed accepted JSON`);
    }
  }
}

exercise(ConfigValue, reference({ type: "string" }), cases);
exercise(UnrestrictedConfigValue, reference(true), [
  ["nested explicit null", {
    kind: "mapping", entries: [{ key: "null", value: {kind: "sequence", items: [{kind: "value", value: null}] } }],
  }, true],
  ["nested arbitrary JSON", {
    kind: "sequence", items: [{kind: "mapping", entries: [{key: "data", value: {kind: "value", value: [false, {nested: [17]}]}}]}],
  }, true],
  ["missing unrestricted leaf", {
    kind: "sequence", items: [{kind: "mapping", entries: [{key: "data", value: {kind: "value"}}]}],
  }, false],
  ["closed unrestricted leaf rejects extra sibling", {
    kind: "sequence", items: [{kind: "value", value: null, extra: true}],
  }, false],
]);
