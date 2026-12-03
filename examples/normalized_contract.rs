use std::io::{self, Write};

use wesley_zod::{
    ContractField, ContractSchema, FieldPresence, ObjectClosure, Pattern, emit_contract_zod,
};

fn main() -> Result<(), Box<dyn std::error::Error>> {
    let fields = [
        ContractField {
            name: "description",
            schema: ContractSchema::String,
            presence: FieldPresence::Optional,
            nullable: false,
        },
        ContractField {
            name: "base",
            schema: ContractSchema::String,
            presence: FieldPresence::Required,
            nullable: true,
        },
        ContractField {
            name: "code",
            schema: ContractSchema::StringMatching(Pattern {
                source: r"^[A-Z]+/\d{2}$",
                flags: "i",
            }),
            presence: FieldPresence::Required,
            nullable: false,
        },
    ];
    let closure = if std::env::args().nth(1).as_deref() == Some("open") {
        ObjectClosure::Open
    } else {
        ObjectClosure::Closed
    };
    let schema = ContractSchema::Object {
        fields: &fields,
        closure,
    };
    io::stdout()
        .lock()
        .write_all(emit_contract_zod("ExampleContract", &schema)?.as_bytes())?;
    Ok(())
}
