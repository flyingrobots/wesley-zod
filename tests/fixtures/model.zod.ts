import { z as $z } from "zod";
import type * as $types from "./model.types.js";
const $ownFields = (value: unknown): unknown => typeof value === "object" && value !== null && !globalThis.Array.isArray(value) ? new globalThis.Proxy(globalThis.Object.create(null), {
	get: (_target, key) => globalThis.Object.hasOwn(value, key) ? globalThis.Reflect.get(value, key) : undefined,
	has: (_target, key) => globalThis.Object.hasOwn(value, key)
}) : value;
export const KindA = $z.enum(["a"]);
export const KindB = $z.enum(["b"]);
const $raw_A = $z.object({
	kind: KindA,
	value: $z.lazy((): $z.ZodType<$types.Node> => Node).nullable()
});
export const A = $z.preprocess($ownFields, $raw_A);
const $raw_B = $z.object({
	kind: KindB,
	value: $z.int32()
});
export const B = $z.preprocess($ownFields, $raw_B);
const $raw_Filter = $z.object({ search: $z.string().nullable().optional() });
export const Filter = $z.preprocess($ownFields, $raw_Filter);
const $raw_Node = $z.object({
	children: $z.array($z.lazy((): $z.ZodType<$types.Node> => Node)),
	name: $z.string()
});
export const Node = $z.preprocess($ownFields, $raw_Node);
export const Choice = $z.preprocess($ownFields, $z.discriminatedUnion("kind", [$raw_A, $raw_B]));
type $Check<T extends true> = T;
type $Equal<
	A,
	B
> = (<T>() => T extends A ? 1 : 2) extends <T>() => T extends B ? 1 : 2 ? true : false;
export type $WesleyZodChecks = [$Check<$Equal<$z.infer<typeof A>, $types.A>>, $Check<$Equal<$z.infer<typeof B>, $types.B>>, $Check<$Equal<$z.infer<typeof Choice>, $types.Choice>>, $Check<$Equal<$z.infer<typeof Filter>, $types.Filter>>, $Check<$Equal<$z.infer<typeof KindA>, $types.KindA>>, $Check<$Equal<$z.infer<typeof KindB>, $types.KindB>>, $Check<$Equal<$z.infer<typeof Node>, $types.Node>>];
