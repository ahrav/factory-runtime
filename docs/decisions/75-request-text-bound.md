## 2026-12-21: A request's text holds at most 192 KiB

**Decision:** the request's one reader, `Request::parse`, refuses a text of
more than 196,608 bytes (192 KiB), counted in UTF-8 bytes over the whole text
as the file gave it, by the field `text`, with the text's size and the bound.
The command reads no more of a file than one byte above the bound and refuses
a longer one in the reader's words, ahead of any start; the workflow and each
activity refuse such a text by the reader the same way. A worker of this build
does not carry on an update that an earlier build started with a longer text,
since its reader refuses that text on replay; issue 13 holds a history to the
build that wrote it. The entry "A request has one form and one reader" stays
as written: the text still stands in each payload, and this bound holds what
the text costs there.

**Reason:** the engine refuses a payload above its limit, and each carried
form escapes the text again: up to twice its bytes in the workflow's or an
activity's input, and up to four times in the record's read-out as a query's
encoded answer. A request near the largest that started had its target
changed and got no reply, since its reply's input was above the limit (issue
75). Measured on one quote-dense request with short, fixed names and paths:
at 256 KiB of text the encoded read-out at the acceptance was 1,049,021
bytes, above 1 MiB, which issue 75 names as the cap proposed for that answer
and which no code of this change holds; at 192 KiB the serialized
`RequestFile` is 393,110 bytes and the encoded read-out 786,877 bytes, which
leaves 261,699 bytes of that 1 MiB for other record data. These are one
fixture's sizes and no maxima over all valid requests: the carried path has
no bound of its own. `tests/read_out.rs` holds them as ceilings, so a format
that grows them fails a check.

**What would change it:** a carried form that escapes the text no further, a
record that reads out in parts, or a request inside the bound that the engine
refuses at a payload's limit.
