import { z as $z } from "zod";
import type * as $types from "./model.types.js";
export const KindA = $z.enum(["a"]);
export const KindB = $z.enum(["b"]);
export const A = $z.object({
	kind: KindA,
	value: $z.lazy((): $z.ZodType<$types.Node> => Node).nullable()
});
export const B = $z.object({
	kind: KindB,
	value: $z.int32()
});
export const Filter = $z.object({ search: $z.string().nullable().optional() });
export const Node = $z.object({
	children: $z.array($z.lazy((): $z.ZodType<$types.Node> => Node)),
	name: $z.string()
});
export const Choice = $z.discriminatedUnion("kind", [A, B]);
type $Check<T extends true> = T;
export type $WesleyZodChecks = [$Check<[$z.infer<typeof A>] extends [$types.A] ? [$types.A] extends [$z.infer<typeof A>] ? true : false : false>, $Check<[$z.infer<typeof B>] extends [$types.B] ? [$types.B] extends [$z.infer<typeof B>] ? true : false : false>, $Check<[$z.infer<typeof Choice>] extends [$types.Choice] ? [$types.Choice] extends [$z.infer<typeof Choice>] ? true : false : false>, $Check<[$z.infer<typeof Filter>] extends [$types.Filter] ? [$types.Filter] extends [$z.infer<typeof Filter>] ? true : false : false>, $Check<[$z.infer<typeof KindA>] extends [$types.KindA] ? [$types.KindA] extends [$z.infer<typeof KindA>] ? true : false : false>, $Check<[$z.infer<typeof KindB>] extends [$types.KindB] ? [$types.KindB] extends [$z.infer<typeof KindB>] ? true : false : false>, $Check<[$z.infer<typeof Node>] extends [$types.Node] ? [$types.Node] extends [$z.infer<typeof Node>] ? true : false : false>];
