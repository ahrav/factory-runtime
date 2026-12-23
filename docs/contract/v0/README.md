# The fixtures of the contract at `version` 0

Request, result and limits' files that read as [the contract's document](../v0.md) states, for a
party that writes a client of its own, and the record's read-outs that part 11 states.
`tests/formats.rs` holds each request, result and limits' file to the runtime's own readers, in
`each_fixture_of_the_contract_reads_as_its_place_says` and
`each_limits_fixture_of_the_contract_reads_as_its_place_says`, so a reader in another language
can be held to the same files.

A file's place says how it reads:

- `request/accepted/` and `result/accepted/`: the reader takes the file.
- `request/refused/<field>/` and `result/refused/<field>/`: the reader refuses the file by the
  field `<field>`, as parts 2 and 3 of the document state, but for one request under
  `request/refused/result/`, named below, which the reader takes and the check of the paths behind
  it refuses by that field.
- `request/not-an-object/` and `result/not-an-object/`: the reader refuses the file as no JSON
  object, with no field named.
- `limits/accepted/`, `limits/refused/<field>/` and `limits/not-an-object/`: the same for the
  limits' file of part 10, held by `each_limits_fixture_of_the_contract_reads_as_its_place_says`;
  a field of an entry is named as `limits[<n>].<field>`, the first entry's `n` being 0.
- `record/`: five read-outs of the record, one of each `state`, each named by its state. Each is,
  byte for byte, the read-out of a scripted course of one update over the runtime's transition
  function, held by `each_fixture_is_the_read_out_of_its_course_byte_for_byte` in
  `tests/read_out.rs`, which needs no stack; `each_name_and_word_of_a_read_out_stands_in_its_table`
  holds the tables of part 11 to them. A reader of read-outs of its own can be held to these
  files.

`request/accepted/` holds a request with its `owner` and `successor`, one with neither, whose
address a holders file resolves, and one whose duty tells the allocation of its namespace.

`result/accepted/` holds the shapes that the runtime writes, with each value of `effect` once at
least: `completed`, in the owner's name and
in the successor's; `failed` at `assignment`; at `application`, with the change read `absent` and
with it read `applied`; and at `verification`, read `absent` with the verifier's evidence and
`unread` without it. Each file with no `effect` is, byte for byte, a result that a run on the
local stack left, with its names and its directory replaced; each with one was written by hand,
as the writer lays it. The test holds the writer to those
bytes: the indentation, the order of the fields and the line feed at the end. The paths in the
files name nothing on a reader's host.

A reader of one's own that ends at status 0 where it takes a file, and above 0 where it refuses
one, is held to the results from this directory by:

    for file in result/accepted/*.json; do
        your-reader "$file" || echo "refused, where the contract takes it: $file"
    done
    for file in result/refused/*/*.json result/not-an-object/*.json; do
        your-reader "$file" && echo "taken, where the contract refuses it: $file"
    done

Five files, each named `repeated.json`, hold a repeated field. Many JSON parsers keep one value of
a repeated name, and a reader built on one takes these five where the runtime's refuses them; a
parser that reports each occurrence, as `jq --stream` does, can refuse them. One request,
`request/refused/result/a-directory-of-the-runtime-in-another-letter-case.json`, is refused behind
the reader, by the check of the paths against the runtime's directories (part 2), which its
result's name alone fails. The files hold no other of the rules that need a file system or a
server: the rest of that check, the files beside the result (part 4) and the commands (part 6).
