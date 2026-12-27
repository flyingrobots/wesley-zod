# Wesley Zod

This target emits Zod 4 schemas for each declared type in a published [Wesley](https://github.com/flyingrobots/wesley) L1 IR document. The generated file checks that the inferred type of each validator equals its matching type from Wesley’s TypeScript emitter.

## Generate schemas

Build the target with Cargo. Give it a JSON document from Wesley on standard input and a module specifier for the matching TypeScript output. The target writes TypeScript on standard output. The reference example uses the released Wesley lowerer and declaration-only TypeScript emitter for the same IR. Run these commands from the repository root with your SDL in `model.graphql`.

```bash
bun install --frozen-lockfile --ignore-scripts
cargo run --locked --example reference -- ir model.graphql > model.ir.json
cargo run --locked --example reference -- typescript model.ir.json > model.types.ts
cargo run --locked -- --types-module ./model.types.js < model.ir.json > model.zod.ts
./node_modules/.bin/tsc --strict --noEmit --target ES2022 --module NodeNext --moduleResolution NodeNext model.types.ts model.zod.ts
```

_Listing 1. Generate validators and check both generated files using the pinned TypeScript compiler._

Import a named schema from `model.zod.ts` to parse a value. The checks compare the emitted declarations at compile time and add no runtime code. The declaration-only path includes root types such as `Query`. Wesley’s operation-aware CLI emits separate operation bindings for those roots. Record validators wrap Zod objects to enforce own fields. Use `.refine` to add validation rules to an exported validator.

## Emit a normalized consumer contract

Use `emit_contract_zod` to render a named Zod validator from a `ContractSchema`. A field specifies presence and nullability independently. An object can keep or reject additional own string properties. String patterns take their ECMAScript source and flags from the consumer.

The [normalized contract example](examples/normalized_contract.rs) shows an optional string, a required nullable string, a closed object, and a case-insensitive pattern. The witness runs its generated validator and checks the inferred type against an independently declared TypeScript shape.

The contract also supports booleans, finite numbers, integers, scalar literals, string enums, and lists. Numeric and list bounds are inclusive. Integers follow JavaScript's finite integral representation without a GraphQL 32-bit or JavaScript safe-integer cap. String-length constraints count Unicode code points and can be combined with an ECMAScript pattern. Pass the consumer's ECMAScript validator to `ValidatedPattern::new` to check the exact source and flags before constructing a constrained text node. The example uses Bun's `RegExp` constructor.

The [structured-values example](examples/contract_values.rs) projects the published Footprint Configuration Names payload and exercises additional constraints on synthetic values. Its witness checks the generated type and compares the Zod validator against the published JSON Schema with AJV.

Use `emit_contract_document_zod` to supply local non-recursive definitions and a format checker. It supports conjunction, inclusive and exact-one alternatives, predicates with negation and conditionals, and arrays whose items must be distinct as JSON values. Field predicates specify whether omission passes. Constrained schemas use the original input for check-only branches and preserve accepted JSON values. Build the generated compound module with Zod 4.6.7. For formats, provide a module with a named `checkFormat(format, value): boolean` export accepting `uri` and `date-time`. The example uses AJV 2020-12 and ajv-formats 3.0.1.

The compound and structured witnesses cover the primitive and compound inventory from the nine published Footprint formats. Footprint owns end-to-end generation and parity for each complete payload.

The emitter checks each distinct branch in a conjunction against the original input. References shared through nested conjunctions reuse a single check. Exact-one alternatives evaluate their matching branches separately.

A failure inside `AnyOf`, `OneOf` or any other compound rule is reported as one issue at the root. Use `Discriminated` where every alternative is an object that requires a distinct literal in the same field. Zod then reports the path and the limit that failed, and `z.toJSONSchema` can convert the contract. `Described` adds text to any schema, which Zod carries into the JSON Schema. The [discriminated example](examples/discriminated_contract.rs) shows both. A root that also uses a compound rule or a named reference still reports a single issue.

Use `emit_contract_document_zod_with_types` to emit recursive named definitions. Pass a TypeScript module that exports the names in each recursive component. The emitter declares lazy validators and checks their bodies against those exported types. Every cycle must consume an object field or array element. The [recursive example](examples/recursive_contract.rs) validates finite nested JSON and checks its inferred type against a separate module.

| Format | Representative exercises |
| --- | --- |
| Blast radius | Required and optional triggers, Boolean literal predicates, conjunction and negation |
| Comment | Booleans, scalar literals, nullable values and exact patterns |
| Composition | Inclusive numeric and array bounds, named references, overlapping alternatives |
| Configuration Names | Captured CLI payload, nested arrays, enums, integer lines, presence and nullability |
| Dependency Registry | URI validation, string or integer references |
| Landing | Open and closed objects, Boolean values |
| Overlap | Unavailable reason and forbidden stack, lexical file count, object and primitive uniqueness, date-time |
| Persisted Formats | Inclusive branches for hunk evidence |
| Revert Scenarios | Exact-one branches selected by literal checkpoints |

## Supported IR

The target reads IR 1.0.0 and 1.1.0 through `wesley-ir` 0.4.0-alpha.2 from crates.io. Unsupported wire versions and invalid declarations produce a diagnostic on standard error and exit with status 1. The GraphQL name `await` is refused because the pinned TypeScript emitter generates an invalid top-level type for it. [Upstream issue](https://github.com/flyingrobots/wesley-typescript/issues/9)

| IR | Generated validator |
| --- | --- |
| Objects, interfaces, and input objects | Zod objects with named own properties and fields inherited from GraphQL interfaces |
| Nullable fields and nested lists | Nullability at each IR level. Nullable input fields also permit omission, matching the TypeScript emitter |
| Enums | Zod enums over GraphQL values, including single-value enums |
| Unions | Discriminated unions when every member has a required enum field with disjoint values. Other multi-member unions use `z.union` |
| References | Direct references to initialized schemas and `z.lazy` for forward and recursive references |
| GraphQL scalars | String and ID as strings, Boolean as boolean, Float as finite number, and Int as signed 32-bit integer |
| Custom scalars | `unknown` in TypeScript, with the IR’s non-null constraint enforced at runtime |

_Table 1. Structural validation emitted from the published IR._

Directive applications are opaque data in this generic target. The published IR carries their syntax, and the canonical constraint proposal was closed after the decision to leave directive meaning to consumer targets. Runtime patterns, ranges, refinements, transforms, custom scalar semantics, and wire aliases require the corresponding consumer contract. The generator follows the TypeScript target's handling of input shape and leaves default application to the GraphQL layer. [Constraint decision](https://github.com/flyingrobots/wesley/issues/857) · [External target decision](https://github.com/flyingrobots/wesley/issues/882)

## Verify the emitter

```bash
bun install --frozen-lockfile --ignore-scripts
cargo fmt --all --check
cargo clippy --locked --all-targets -- -D warnings
cargo test --locked
scripts/witness.sh
```

The witness uses the published Wesley lowerer and TypeScript emitter from release `0.4.0-alpha.2`. It checks the golden output byte-for-byte, renders the same IR twice, compiles the results with TypeScript, and exercises the emitted validators in Bun. A deliberate change to the independently emitted TypeScript type triggers a compiler error.

Pass a School checkout to `scripts/witness.sh` to run the School playback. The script reads an immutable commit from that checkout and leaves its files untouched. It lowers the original School SDL and compiles all 63 generated schema checks against the TypeScript emitter. The runtime comparison replays the cases from School’s decision-note edge test and adds UUID and discriminator controls. Five of 15 accept/reject outcomes agree. For one accepted note the handwritten parser trims whitespace from its reason, while the generated parser preserves the original string. The generated structural schemas accept ten cases the handwritten schemas reject because the SDL omits constraints for UUIDs, rules, text, evidence, or related fields. Keep the handwritten School validators where those constraints are required. [School SDL](https://github.com/flyingrobots/school/blob/ab1ebe0e0e24be8d3e2c8d635877450c1ee9a76f/server/schema/school.graphql) · [School tests](https://github.com/flyingrobots/school/blob/ab1ebe0e0e24be8d3e2c8d635877450c1ee9a76f/server/core/school.test.ts)

## Code generation

The target builds a TypeScript module as an `oxc_ast` tree and prints it with `oxc_codegen`. Identifiers, expressions, types, and literals are AST nodes. The compiler and the TypeScript target are dependencies of the verification harness. The target itself depends on the published IR types.

## License

Apache 2.0. See [LICENSE](LICENSE) and [NOTICE](NOTICE).
