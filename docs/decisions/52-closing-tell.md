## 2026-12-24: A resumed duty that ends with no reply closes behind its closing tell's outcome

**Decision:** where a task closes a duty's record with nothing open and sends
its closing tell, the workflow waits for the outcome of that signal and then
ends. So an allocation that stands has taken the tell by the duty's close,
where the engine did not refuse it.
Only a duty that a resume took up ends so, where the target refused its
install or the request's deadline, or a cancel request, which is taken as that
deadline is, came with none returned. The outcome alone
ends the wait, a refusal or the lack of an allocation as well, and nothing
else is read from it.

This narrows the entry "A duty tells the allocation where its request says
so, and the allocation's history turns with its record whole" (2026-12-22,
issue 106) in two of its sentences: that the last tell goes in the task that
fixes the result, since such an end fixes none, and that nothing follows a
tell but one task that its outcome brings, since here that task ends the
duty. A duty whose request holds no `tell`, and every end with a reply,
command what they did.

**A break of replay across builds:** a closed duty that ended so under a
build between pull request 178 and this change does not read out on this
build. `docs/UPGRADING.md` declares it.

**Reason:** the engine drops a signal sent in the task that ends its
workflow, so the allocation counted such a duty until the first task behind
the request's deadline that brought it a change or a tell. The engine
answers the signal also where no allocation stands, so the wait takes no
timer and no activity.

**Limits:** the engine records no outcome while it tries a signal again, as
where it cannot reach the allocation's part of its own store. The workflow
then stays open over a closed record, also past the request's deadline, and
where no outcome comes a termination ends it. And the wait is for the closing
tell alone: the engine keeps no order between two tells, so an earlier one
that a later task of the allocation reads behind the closing one still puts
the duty back until its request's deadline, as the entry "The allocation's
record holds the requested limits under a version and each open duty's latest
summary" (2026-12-21, issue 101) has it.

**What would change it:** an engine that sends the signals of a workflow's
last task; or an engine's fault that holds such an end open in use, which
asks for a bound on the wait.
