#!/usr/bin/env bash
set -euo pipefail

repo=$(cd -- "$(dirname -- "${BASH_SOURCE[0]}")/.." && pwd)
cd -- "$repo"
cargo build --locked --bin wesley-zod --example reference --example normalized_contract --example contract_values --example compound_contract --example recursive_contract --example unrestricted_contract --example discriminated_contract
case_dir=$(mktemp -d "$repo/target/wesley-zod-witness.XXXXXX")
generator="$repo/target/debug/wesley-zod"
reference="$repo/target/debug/examples/reference"
compiler="$repo/node_modules/.bin/tsc"
check() {
  "$compiler" --strict --noEmit --module NodeNext --moduleResolution NodeNext --target ES2022 "$@"
}

if [[ -c /dev/full ]]; then
  printf '%s\n' 'type Query { id: ID }' > "$case_dir/small.graphql"
  if "$reference" ir "$case_dir/small.graphql" > /dev/full 2> "$case_dir/reference-output.log"; then
    echo "The reference lowerer accepted an unwritable IR output" >&2
    exit 1
  fi
fi

cp tests/model.witness.ts "$case_dir/"
"$reference" typescript tests/fixtures/model.json > "$case_dir/model.types.ts"
"$generator" --types-module ./model.types.js < tests/fixtures/model.json > "$case_dir/model.zod.ts"
"$generator" --types-module ./model.types.js < tests/fixtures/model.json > "$case_dir/model.second.ts"
cmp "$case_dir/model.zod.ts" "$case_dir/model.second.ts"
cmp "$case_dir/model.zod.ts" tests/fixtures/model.zod.ts
check "$case_dir/model.zod.ts"
bun "$case_dir/model.witness.ts"

"$repo/target/debug/examples/normalized_contract" > "$case_dir/normalized-contract.zod.ts"
"$repo/target/debug/examples/normalized_contract" open > "$case_dir/normalized-open.zod.ts"
cp tests/normalized-contract.witness.ts "$case_dir/"
check "$case_dir/normalized-contract.witness.ts"
bun "$case_dir/normalized-contract.witness.ts"
unrestricted="$repo/target/debug/examples/unrestricted_contract"
"$unrestricted" > "$case_dir/unrestricted-contract.zod.ts"
"$unrestricted" optional > "$case_dir/unrestricted-optional.zod.ts"
"$unrestricted" non-null > "$case_dir/unrestricted-non-null.zod.ts"
"$unrestricted" reference > "$case_dir/unrestricted-reference.zod.ts"
cp tests/unrestricted-contract.witness.ts "$case_dir/"
check "$case_dir/unrestricted-contract.witness.ts"
bun "$case_dir/unrestricted-contract.witness.ts"
"$repo/target/debug/examples/contract_values" > "$case_dir/contract-values.zod.ts"
"$repo/target/debug/examples/contract_values" > "$case_dir/contract-values-repeat.zod.ts"
cmp "$case_dir/contract-values.zod.ts" "$case_dir/contract-values-repeat.zod.ts"
"$repo/target/debug/examples/contract_values" controls > "$case_dir/contract-controls.zod.ts"
"$repo/target/debug/examples/contract_values" array > "$case_dir/contract-array.zod.ts"
cp tests/contract-values.witness.ts tests/fixtures/footprint-configuration-names.*.json "$case_dir/"
check "$case_dir/contract-values.witness.ts"
bun "$case_dir/contract-values.witness.ts"

expect_invalid_pattern() {
  if "$repo/target/debug/examples/contract_values" pattern "$1" "$2" \
      > "$case_dir/invalid-pattern.ts" 2> "$case_dir/invalid-pattern.log"; then
    echo "Accepted invalid ECMAScript constructor arguments" >&2
    exit 1
  fi
  test ! -s "$case_dir/invalid-pattern.ts"
  grep -qF 'Invalid ECMAScript text pattern' "$case_dir/invalid-pattern.log"
}
expect_invalid_pattern '[' 'u'
expect_invalid_pattern 'abc' 'gg'
expect_invalid_pattern '\A' 'u'
for pattern in '' '/' $'\n' '\p{Letter}'; do
  "$repo/target/debug/examples/contract_values" pattern "$pattern" 'u' > "$case_dir/constructor-pattern.ts"
  bun "$case_dir/constructor-pattern.ts"
done
"$repo/target/debug/examples/contract_values" pattern 'x{9007199254740992}' '' > "$case_dir/constructor-pattern.ts"
bun "$case_dir/constructor-pattern.ts"

"$repo/target/debug/examples/compound_contract" > "$case_dir/compound-contract.zod.ts"
"$repo/target/debug/examples/compound_contract" > "$case_dir/compound-contract-repeat.zod.ts"
cmp "$case_dir/compound-contract.zod.ts" "$case_dir/compound-contract-repeat.zod.ts"
cp tests/compound-contract.witness.ts tests/contract-formats.ts "$case_dir/"
check "$case_dir/compound-contract.witness.ts"
bun "$case_dir/compound-contract.witness.ts"
"$repo/target/debug/examples/compound_contract" open > "$case_dir/open-reference.zod.ts"
"$repo/target/debug/examples/compound_contract" shared > "$case_dir/shared-reference.zod.ts"
test "$(grep -Fc "\$reference0" "$case_dir/shared-reference.zod.ts")" -eq 2
"$repo/target/debug/examples/compound_contract" mixed > "$case_dir/mixed-reference.zod.ts"
cp tests/reference-contract.witness.ts "$case_dir/"
check "$case_dir/reference-contract.witness.ts"
bun "$case_dir/reference-contract.witness.ts"

"$repo/target/debug/examples/discriminated_contract" > "$case_dir/discriminated-contract.zod.ts"
"$repo/target/debug/examples/discriminated_contract" > "$case_dir/discriminated-contract-repeat.zod.ts"
cmp "$case_dir/discriminated-contract.zod.ts" "$case_dir/discriminated-contract-repeat.zod.ts"
cp tests/discriminated-contract.witness.ts "$case_dir/"
check "$case_dir/discriminated-contract.witness.ts"
bun "$case_dir/discriminated-contract.witness.ts"

"$repo/target/debug/examples/recursive_contract" > "$case_dir/recursive-contract.zod.ts"
"$repo/target/debug/examples/recursive_contract" > "$case_dir/recursive-contract-repeat.zod.ts"
cmp "$case_dir/recursive-contract.zod.ts" "$case_dir/recursive-contract-repeat.zod.ts"
"$repo/target/debug/examples/recursive_contract" unrestricted > "$case_dir/recursive-unrestricted.zod.ts"
cp tests/recursive-contract.witness.ts tests/fixtures/recursive-contract.types.ts tests/fixtures/recursive-unrestricted.types.ts "$case_dir/"
check "$case_dir/recursive-contract.witness.ts"
bun "$case_dir/recursive-contract.witness.ts"
mkdir -- "$case_dir/recursive-mismatch"
cp "$case_dir/recursive-contract.zod.ts" "$case_dir/recursive-mismatch/"
sed 's/value: string/value: number/' "$case_dir/recursive-contract.types.ts" > "$case_dir/recursive-mismatch/recursive-contract.types.ts"
if check "$case_dir/recursive-mismatch/recursive-contract.zod.ts" > "$case_dir/recursive-mismatch/compiler.log" 2>&1; then
  echo "Strict TypeScript accepted a mismatched recursive type" >&2
  exit 1
fi
grep -qF "Type 'false' does not satisfy the constraint 'true'" "$case_dir/recursive-mismatch/compiler.log"

mkdir -- "$case_dir/mutation"
cp "$case_dir/model.zod.ts" "$case_dir/mutation/"
sed 's/search?: string/search?: number/' "$case_dir/model.types.ts" > "$case_dir/mutation/model.types.ts"
if check "$case_dir/mutation/model.zod.ts" > "$case_dir/mutation/compiler.log" 2>&1; then
  echo "Strict TypeScript accepted a deliberately mutated type" >&2
  exit 1
fi
grep -F "Type 'false' does not satisfy the constraint 'true'" "$case_dir/mutation/compiler.log"

"$reference" ir tests/fixtures/structure.graphql > "$case_dir/structure.ir.json"
"$reference" typescript "$case_dir/structure.ir.json" > "$case_dir/structure.types.ts"
"$generator" --types-module ./structure.types.js < "$case_dir/structure.ir.json" > "$case_dir/structure.zod.ts"
cp tests/structure.witness.ts tests/structure-consumer.witness.ts "$case_dir/"
check "$case_dir/structure.zod.ts" "$case_dir/structure-consumer.witness.ts"
bun "$case_dir/structure.witness.ts"
bun "$case_dir/structure-consumer.witness.ts"
cp "$case_dir/structure.zod.ts" "$case_dir/mutation/"
sed 's/Payload = unknown/Payload = any/' "$case_dir/structure.types.ts" > "$case_dir/mutation/structure.types.ts"
if check "$case_dir/mutation/structure.zod.ts" > "$case_dir/mutation/any.log" 2>&1; then
  echo "Strict TypeScript accepted an any alias in place of the inferred unknown type" >&2
  exit 1
fi
grep -F "Type 'false' does not satisfy the constraint 'true'" "$case_dir/mutation/any.log"

"$reference" ir tests/fixtures/reserved.graphql > "$case_dir/reserved.ir.json"
"$reference" typescript "$case_dir/reserved.ir.json" > "$case_dir/reserved.types.ts"
if check "$case_dir/reserved.types.ts" > "$case_dir/reserved-types.log" 2>&1; then
  echo "The pinned Wesley TypeScript target unexpectedly supports the reserved binding" >&2
  exit 1
fi
grep -F 'error TS1262' "$case_dir/reserved-types.log"
if "$generator" --types-module ./reserved.types.js < "$case_dir/reserved.ir.json" > "$case_dir/reserved.zod.ts" 2> "$case_dir/reserved-zod.log"; then
  echo "The Zod target accepted a reserved binding the TypeScript target cannot emit" >&2
  exit 1
fi
test ! -s "$case_dir/reserved.zod.ts"
grep -F 'Cannot match the Wesley TypeScript target for GraphQL type "await"' "$case_dir/reserved-zod.log"

if [[ $# -eq 1 ]]; then
  school_pin=ab1ebe0e0e24be8d3e2c8d635877450c1ee9a76f
  git -C "$1" archive "$school_pin" server/schema/school.graphql server/core/model.ts | tar -xf - -C "$case_dir"
  "$reference" ir "$case_dir/server/schema/school.graphql" > "$case_dir/school.ir.json"
  "$reference" typescript "$case_dir/school.ir.json" > "$case_dir/school.types.ts"
  "$generator" --types-module ./school.types.js < "$case_dir/school.ir.json" > "$case_dir/school.zod.ts"
  cp tests/school.witness.ts "$case_dir/"
  check "$case_dir/school.zod.ts"
  bun "$case_dir/school.witness.ts"
fi
