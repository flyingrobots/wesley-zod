use std::io::{self, Write};

use wesley_zod::{ContractField, ContractSchema, FieldPresence, ObjectClosure, emit_contract_zod};

fn main() -> Result<(), Box<dyn std::error::Error>> {
    let mode = std::env::args().nth(1);
    let fields = [
        ContractField {
            name: "kind",
            schema: ContractSchema::Literal(wesley_zod::ContractLiteral::String("value")),
            presence: FieldPresence::Required,
            nullable: false,
        },
        ContractField {
            name: "value",
            schema: ContractSchema::Unknown,
            presence: if mode.as_deref() == Some("optional") {
                FieldPresence::Optional
            } else {
                FieldPresence::Required
            },
            nullable: mode.as_deref() != Some("non-null"),
        },
    ];
    let schema = ContractSchema::Object {
        fields: &fields,
        closure: ObjectClosure::Closed,
    };
    io::stdout()
        .lock()
        .write_all(emit_contract_zod("ExampleValue", &schema)?.as_bytes())?;
    Ok(())
}
