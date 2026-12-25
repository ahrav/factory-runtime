# The fixtures of the contract at `version` 0

Request, result and limits' files that read as [the contract's document](../v0.md) states, for a
party that writes a client of its own, and the record's read-outs that part 11 states. For a party
that writes an applier and a verifier, `fence/cases.sh` runs the cases of the last section below.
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

## The cases of the target's fence

`fence/cases.sh` runs an applier and its verifier, of a target of any kind, through eight cases of
part 4's rules of the target's side: one stored version for a request id, a lower version refused
with the target as it was, no interleaving of two appliers, and no exclusion left shut by a killed
one. Each case names in the script the sentence it holds. The release's `conformance_tests` hold
the formats of the request and the result; these cases hold what a party's own two programs do at
their target. A pass grants no use.

Three variables give the commands, each split into words at white space with no pattern expanded:

- `FRESH` takes one word more, an absolute path that names nothing in a directory that stands, and
  makes a target there that holds no request's change;
- `APPLY` and `VERIFY` are the worker's `--apply` and `--verify`, and take an instruction and an
  evidence path. No command receives `TEMPORAL_ADDRESS` or `TEMPORAL_NAMESPACE`.

The commands run in directories of the script's own, with their temporary files in another, so each
file that a command names stands in it by its absolute path. For the shipped pair a file of three
lines makes a fresh target:

    set -eu
    mkdir -- "$1"
    printf '# Dashboard\n' >"$1/dashboard.md"

With its absolute path in `fresh`, this runs the cases from the repository's top directory:

    FRESH="sh $fresh" APPLY="sh $PWD/examples/dashboard-update/apply.sh" \
        VERIFY="sh $PWD/examples/dashboard-update/verify.sh" sh docs/contract/v0/fence/cases.sh

`TRIALS` is the count of moments in cases 5 and 6, 24 where it is not set. The script needs a POSIX
shell, `setsid` of util-linux, `grep`, GNU `sed`, `iconv`, and `cat`, `date`, `mkdir`, `mktemp`, `rm`,
`sleep` and `timeout` of GNU coreutils, and starts no engine and no store. Its standard output
holds one line a case, which begins with `ok`, `FAILED` or `not judged`, and a line with the three
counts. Where a case failed, one line more says that it can ask more of a pair than part 4 does, and
names the last section below. What the commands print goes to its standard error. It ends at status

- 0 where all eight cases passed;
- 1 where a case failed;
- 2 where the cases could not run: a program or a variable is missing, `TRIALS` is no whole number
  from 1 to 9999, or `FRESH` made no target;
- 3 where none failed and one was not judged. An applier's status 3 is another word, its refusal of
  a lower version.

Ended by a HUP, an INT, a QUIT, a PIPE or a TERM, it ends at 128 and that signal's number. At each
of these ends it kills the commands that still run and removes what it made, the targets among it;
where a file system is mounted there it removes nothing and names the directory. It signals no
process that took the number of an ended command: `/proc` gives the start that tells the two apart.

A case reads `not judged` where the verifier stated no item that the case rests on, which its line
names: part 4 lets a read state no finding and no revision. The pair is then not shown to keep the
sentences of the cases named. The party has its verifier state the item where its read gives one, or
holds those sentences by a check of its own. Case 6 reads so as well where no install returned
within a second beside the stopped application, as at a target whose installs take longer.
Evidence that is a link, or that is no UTF-8 text to its end, states no item, and an application or
an install that leaves such evidence left none: the worker takes it as none (parts 4 and 5).
An item whose value is nothing but white space, each character that Unicode counts as such among
it, states nothing, as for the worker. An item's line counts up to 256 bytes with its end, so a last
line that no line feed ends may hold 256 bytes of its own.

A pass of cases 5 and 6 is no proof. They stop an application at moments that a clock spreads over
one and a half times one measured run, and a fault whose window lies between two moments passes; a
higher `TRIALS` sets the moments closer. Where the host is busier at the moments than at that
measure, each moment comes early in its application, and a fault late in the run passes: an applier
with no lock passes case 6 where each moment comes ahead of its comparison. A moment of case 6 at
which the application had already
ended when the install returned counts as a moment and probes nothing. The cases do not see:

- a lock released ahead of the store's sync, or behind it on an install's course;
- a stored version that no sync made durable, since the cases cut no power;
- an application that stores no version where an install alone does: each lower version that the
  cases state follows an install;
- a stored version kept under the target's text, where two texts name one target: the cases name
  each target by one text;
- a look for the change that takes another request's equal change for its own at a target whose
  verifier tells the two apart: no case makes one change under two request ids at one target;
- an id's lifetime at a target, and an install at a target that does not stand;
- the evidence's text, beyond that it is UTF-8 and not blank: evidence of characters that show
  nothing alone, such as a byte order mark, counts here and is none to the worker (part 5);
- how long an applier waits for its exclusion, but that each command of the cases ends inside the 60
  seconds of part 4;
- a verifier that states one revision whatever the target holds.

### The cases ask more of a pair than part 4 does

A pair that keeps part 4 fails a case where:

- its read side lags: a read that states no finding and ends above status 0, behind an application
  that ended at 0, fails the case, and the cases read once;
- its revision moves with the stored version too, since a revision that changed counts as a target
  that changed;
- its applier takes no plain sentence as a change, or its target cannot hold the changes of eight
  requests side by side;
- its applier gives up where another's write came first, in place of trying again inside its 60
  seconds, or takes so long that eight of them, one behind the other, do not end inside them;
- its applier leaves a process of its group behind that holds the exclusion: the worker kills it at
  the command's end, and the cases when they come to that command. Case 6 comes to it behind the
  install, which waits for the exclusion until its 60 seconds end: the case fails, and takes a
  minute for each such moment. Cases 7 and 8 come to it behind each command started ahead of it;
- its command counts on leading its process group, which here the program that holds the limit does;
- `FRESH` starts the service that a target needs: what is left of its group is killed at its end, as
  behind each command, so that service runs ahead of the cases and is the party's to stop.
