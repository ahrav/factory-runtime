//! The two instructions of a lead that the runtime asked for, `ask.md` and `retire.md` under
//! `leads/<k>`: Markdown with the lead's number and its key in one list.

/// The ask instruction of lead `number` of the key, which states the command of its answer, or
/// its retire instruction where `retire`, which states that the lead is retired for the key.
pub fn lead_instruction(scope: &str, responsibility: &str, number: u64, retire: bool) -> String {
    let list = format!("- lead: {number}\n- scope: {scope}\n- responsibility: {responsibility}\n");
    if retire {
        return format!(
            "# Retire the lead\n\nLead {number} is retired for this scope and responsibility: \
             stop serving the key as lead {number}.\n\n{list}"
        );
    }
    format!(
        "# Ask for a lead\n\nThe allocation asks for one more lead of this scope and \
         responsibility. Start serving the key as lead {number}, under a name that no other lead \
         serves under, and answer in that name; duties move to it behind the answer.\n\n{list}\n\
         The answer:\n\n    factory-runtime answer --lead {number} --as <name>\n"
    )
}
