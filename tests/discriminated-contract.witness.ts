import { z } from "zod";
import { Drawing } from "./discriminated-contract.zod.js";

type ExpectTrue<T extends true> = T;
type TypeEqual<X, Y> = (<T>() => T extends X ? 1 : 2) extends
  (<T>() => T extends Y ? 1 : 2) ? true : false;

export type Shapes = ExpectTrue<TypeEqual<z.infer<typeof Drawing>, {
  shapes: (
    | { kind: "circle"; radius: number }
    | { kind: "square"; side: number; note?: string | null | undefined }
  )[];
}>>;

function check(actual: unknown, expected: unknown, label: string): void {
  if (JSON.stringify(actual) !== JSON.stringify(expected)) {
    throw new Error(`${label}: expected ${JSON.stringify(expected)}, found ${JSON.stringify(actual)}`);
  }
}

const circle = { kind: "circle", radius: 0.5 };
const square = { kind: "square", side: 6, note: null };
const issues = (shape: unknown): unknown =>
  Drawing.safeParse({ shapes: [circle, shape] }).error?.issues.map(({ code, path }) => ({ code, path }));

check(Drawing.parse({ shapes: [circle, square] }), { shapes: [circle, square] }, "A valid value is kept");
check(issues({ kind: "circle", radius: 6.1 }), [{ code: "too_big", path: ["shapes", 1, "radius"] }], "A number above its limit");
check(issues({ kind: "square", side: 0.4 }), [{ code: "too_small", path: ["shapes", 1, "side"] }], "A number below its limit");
check(issues({ kind: "circle", side: 1, radius: 1 }), [{ code: "unrecognized_keys", path: ["shapes", 1] }], "A field of another member");
check(issues({ kind: "triangle", side: 1 }), [{ code: "invalid_union", path: ["shapes", 1, "kind"] }], "An unknown discriminator");
check(issues({ side: 1 }), [{ code: "invalid_union", path: ["shapes", 1, "kind"] }], "A missing discriminator");
check(issues(Object.create({ kind: "circle", radius: 1 })), [{ code: "invalid_union", path: ["shapes", 1, "kind"] }], "An inherited discriminator");
check(issues(null), [{ code: "invalid_type", path: ["shapes", 1] }], "Null");

const length = { type: "number", minimum: 0.5, maximum: 6 };
const { $schema: _schema, ...document } = z.toJSONSchema(Drawing, { io: "input" });
const expected = {
  type: "object",
  properties: {
    shapes: {
      description: "Drawn in this order",
      type: "array", minItems: 1, maxItems: 3,
      items: {
        oneOf: [
          {
            description: "A round shape",
            type: "object",
            properties: { kind: { type: "string", const: "circle" }, radius: { ...length, description: "From the center to the edge" } },
            required: ["kind", "radius"],
            additionalProperties: false,
          },
          {
            type: "object",
            properties: {
              kind: { type: "string", const: "square" },
              side: length,
              note: { anyOf: [{ type: "string", description: "Text on the square" }, { type: "null" }] },
            },
            required: ["kind", "side"],
            additionalProperties: false,
          },
        ],
      },
    },
  },
  required: ["shapes"],
  additionalProperties: false,
};
/** The order of keys carries no meaning in a JSON Schema. */
const sorted = (value: unknown): unknown =>
  Array.isArray(value) ? value.map(sorted)
    : typeof value === "object" && value !== null ? Object.fromEntries(Object.entries(value).sort(([a], [b]) => (a < b ? -1 : 1)).map(([key, item]) => [key, sorted(item)]))
      : value;
check(sorted(document), sorted(expected), "The JSON Schema");
