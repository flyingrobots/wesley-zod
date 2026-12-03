use std::io::{self, Write};

use wesley_zod::{
    ContractDefinition, ContractField, ContractLiteral, ContractSchema, FieldPresence,
    ObjectClosure, emit_contract_document_zod,
};

fn main() -> Result<(), Box<dyn std::error::Error>> {
    let mode = std::env::args().nth(1);
    let use_reference = mode.as_deref() == Some("reference");
    let definitions = [ContractDefinition {
        name: "Unrestricted",
        schema: ContractSchema::Unknown,
    }];
    let fields = [
        ContractField {
            name: "kind",
            schema: ContractSchema::Literal(ContractLiteral::String("value")),
            presence: FieldPresence::Required,
            nullable: false,
        },
        ContractField {
            name: "value",
            schema: if use_reference {
                ContractSchema::Reference("Unrestricted")
            } else {
                ContractSchema::Unknown
            },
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
    let output = emit_contract_document_zod("ExampleValue", &schema, &definitions, None)?;
    io::stdout().lock().write_all(output.as_bytes())?;
    Ok(())
}
