import type { z } from "zod";
import { ExampleValue } from "./unrestricted-contract.zod.js";
import { ExampleValue as OptionalValue } from "./unrestricted-optional.zod.js";
import { ExampleValue as NonNullValue } from "./unrestricted-non-null.zod.js";
import { ExampleValue as ReferencedValue } from "./unrestricted-reference.zod.js";

type Equal<X, Y> = (<T>() => T extends X ? 1 : 2) extends
  (<T>() => T extends Y ? 1 : 2) ? true : false;
type Expect<T extends true> = T;

interface RequiredValue {
  kind: "value";
  value: unknown;
}

interface OptionalValueShape {
  kind: "value";
  value?: unknown;
}

export type RequiredShape = Expect<Equal<z.infer<typeof ExampleValue>, RequiredValue>>;
export type ReferencedShape = Expect<Equal<z.infer<typeof ReferencedValue>, RequiredValue>>;
export type OptionalShape = Expect<Equal<z.infer<typeof OptionalValue>, OptionalValueShape>>;

function check(condition: boolean, reason: string): void {
  if (!condition) throw new Error(reason);
}

const samples = [null, "ordinary", 0, false, [0, { deep: [null] }], { items: [{ text: "nested" }] }];
for (const value of samples) {
  const parsed = ExampleValue.parse({ kind: "value", value });
  check(parsed.value === value, "The unrestricted value is preserved as supplied");
  check(ReferencedValue.parse({ kind: "value", value }).value === value, "A named use preserves the same value");
}
check(!ExampleValue.safeParse({ kind: "value" }).success, "A required value cannot be absent");
check(!ReferencedValue.safeParse({ kind: "value" }).success, "A required named value cannot be absent");
check(!ExampleValue.safeParse({ kind: "value", value: null, extra: true }).success, "The enclosing record stays closed");
check(!ExampleValue.safeParse(Object.create({ value: null }, { kind: { value: "value" } })).success, "An inherited value is not present");
check(OptionalValue.safeParse({ kind: "value" }).success, "An optional value may be absent");
check(OptionalValue.safeParse({ kind: "value", value: null }).success, "An optional nullable value accepts explicit null");
check(!NonNullValue.safeParse({ kind: "value", value: null }).success, "The field may exclude explicit null");
check(!NonNullValue.safeParse({ kind: "value" }).success, "A required nonnullable value cannot be absent");
check(NonNullValue.safeParse({ kind: "value", value: [null] }).success, "Only top-level null is excluded");
