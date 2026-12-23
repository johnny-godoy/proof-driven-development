// pdd-status: frozen
// pdd-sha256: bc8db2216580ebb5bbbd997fb552e2f6edab6346a68f8c87dceb09e6b1e284a2
// pdd-method-commit: f0cddff61fa0960351b840cf38e5a6e3c682df2e
// pdd-stale: false
// pdd-source: proposals/0011-several-operations-at-once.md, section 3: "At most this many worker and reviewer sessions run at once."
// pdd-claim: There is free capacity only if fewer sessions run than the limit.
use vstd::prelude::*;
use crate::ready::spec::*;

verus! {

/// The new session is one more, so the limit must not be reached before it starts.
pub open spec fn nothing_starts_at_or_above_the_session_limit(
    operation: OperationFiles,
    running_sessions: u32,
    session_limit: u32,
    holders: Seq<OperationFiles>,
    out: bool,
) -> bool
{
    out ==> running_sessions < session_limit
}

proof fn nothing_starts_at_or_above_the_session_limit_holds(
    operation: OperationFiles,
    running_sessions: u32,
    session_limit: u32,
    holders: Seq<OperationFiles>,
)
    ensures
        nothing_starts_at_or_above_the_session_limit(
            operation,
            running_sessions,
            session_limit,
            holders,
            spec_free_capacity(operation, running_sessions, session_limit, holders),
        ),
{
}

} // verus!
