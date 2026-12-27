# Changelog

All notable changes to this project are recorded here. The format follows [Keep a Changelog](https://keepachangelog.com/en/1.1.0/), and versions follow [Semantic Versioning](https://semver.org/spec/v2.0.0.html).

## Unreleased

### Added

- Emit discriminated unions and descriptions in normalized contracts. They keep Zod's issue paths and convert to JSON Schema. A consumer that matches every `ContractSchema` variant needs two more arms (flyingrobots/wesley-zod#17).

- Emit unrestricted values in normalized contracts while preserving the containing
  object's field presence, nullability, and closure (flyingrobots/wesley-zod#12).

- Emit guarded recursive normalized Zod shapes with lazy references and checks against an independent TypeScript module (flyingrobots/wesley-zod#13).

- Emit compound normalized Zod contracts with check-only predicates, local named references, JSON-value uniqueness, and consumer-selected URI and date-time validation (flyingrobots/wesley-zod#9).

- Emit Zod 4 validators for normalized booleans, bounded numbers and integers, scalar literals, Unicode string lengths, string enums, and lists with cardinality bounds (flyingrobots/wesley-zod#8).

- Emit Zod 4 validators from normalized consumer contracts with independent presence and nullability, object closure, and ECMAScript pattern flags (flyingrobots/wesley-zod#6).

- Emit deterministically printed Zod 4 schemas from the published Wesley L1 IR, with strict type checks against Wesley’s TypeScript target and a pinned School playback (flyingrobots/wesley-zod#1).

- The status of this target against Parley's plan: nothing is required from it, and it will build on wesley-typescript's swc syntax crate.
- The repository, its license, and the rules for how the target generates code (flyingrobots/parley#116, flyingrobots/wesley#882).
