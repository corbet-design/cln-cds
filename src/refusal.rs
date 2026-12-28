//! RFC 9457 problem-details refusals returned by the CLI and library.

use serde::{Deserialize, Serialize};
use std::fmt;

/// The result of every operation: a value, or a [`Refusal`].
pub type Result<T> = std::result::Result<T, Refusal>;

/// The refusal codes.
#[derive(Clone, Copy, Debug, PartialEq, Eq, Hash, Serialize, Deserialize)]
#[serde(rename_all = "snake_case")]
pub enum Code {
    /// The caller's permission does not cover this.
    NotAllowed,
    /// A person must approve first; `approval` names the request.
    NeedsApproval,
    /// The input breaks a rule.
    Invalid,
    /// The input names a thing that does not exist.
    NotFound,
    /// Valid, but collides with the current state.
    Conflict,
    /// The operation cannot answer now; repeating later may succeed.
    Unavailable,
}

/// The one refusal shape. JSON: an RFC 9457 problem details object,
/// `{"type": "/problems/<code>", "title", "status", "detail", "approval"?}`.
#[derive(Clone, Debug, PartialEq, Eq, Serialize, Deserialize)]
#[serde(try_from = "Problem", into = "Problem")]
pub struct Refusal {
    pub code: Code,
    pub reason: String,
    pub approval: Option<String>,
}

const CODES: [(Code, &str, u16, &str); 6] = [
    (Code::NotAllowed, "not-allowed", 403, "Not allowed"),
    (Code::NeedsApproval, "needs-approval", 403, "Needs approval"),
    (Code::Invalid, "invalid", 422, "Invalid input"),
    (Code::NotFound, "not-found", 404, "Not found"),
    (Code::Conflict, "conflict", 409, "Conflict"),
    (Code::Unavailable, "unavailable", 503, "Unavailable"),
];

/// The problem type URI of a code.
pub fn problem_type(code: Code) -> String {
    let (_, slug, _, _) = CODES.iter().find(|c| c.0 == code).expect("every code");
    format!("/problems/{slug}")
}

#[derive(Serialize, Deserialize)]
struct Problem {
    #[serde(rename = "type")]
    kind: String,
    title: String,
    status: u16,
    detail: String,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    approval: Option<String>,
}

impl From<Refusal> for Problem {
    fn from(r: Refusal) -> Problem {
        let (_, _, status, title) = CODES.iter().find(|c| c.0 == r.code).expect("every code");
        Problem {
            kind: problem_type(r.code),
            title: (*title).to_owned(),
            status: *status,
            detail: r.reason,
            approval: r.approval,
        }
    }
}

impl TryFrom<Problem> for Refusal {
    type Error = Refusal;
    fn try_from(p: Problem) -> Result<Refusal> {
        let Some((code, _, status, _)) = CODES.iter().find(|c| problem_type(c.0) == p.kind) else {
            return Err(Refusal::invalid(format!(
                "unknown problem type {:?}",
                p.kind
            )));
        };
        if *status != p.status {
            return Err(Refusal::invalid(format!(
                "problem type {} has status {status}, not {}",
                p.kind, p.status
            )));
        }
        let r = Refusal {
            code: *code,
            reason: p.detail,
            approval: p.approval,
        };
        r.check()?;
        Ok(r)
    }
}

impl Refusal {
    fn of(code: Code, reason: impl Into<String>) -> Self {
        Refusal {
            code,
            reason: reason.into(),
            approval: None,
        }
    }

    pub fn not_allowed(reason: impl Into<String>) -> Self {
        Self::of(Code::NotAllowed, reason)
    }

    pub fn needs_approval(approval: impl Into<String>, reason: impl Into<String>) -> Self {
        Refusal {
            code: Code::NeedsApproval,
            reason: reason.into(),
            approval: Some(approval.into()),
        }
    }

    pub fn invalid(reason: impl Into<String>) -> Self {
        Self::of(Code::Invalid, reason)
    }

    pub fn not_found(reason: impl Into<String>) -> Self {
        Self::of(Code::NotFound, reason)
    }

    pub fn conflict(reason: impl Into<String>) -> Self {
        Self::of(Code::Conflict, reason)
    }

    pub fn unavailable(reason: impl Into<String>) -> Self {
        Self::of(Code::Unavailable, reason)
    }

    pub fn check(&self) -> Result<()> {
        if (self.code == Code::NeedsApproval) != self.approval.is_some() {
            return Err(Refusal::invalid(
                "a refusal names an approval exactly when it needs one",
            ));
        }
        if self.reason.trim().is_empty() {
            return Err(Refusal::invalid("a refusal gives a reason"));
        }
        Ok(())
    }
}

impl fmt::Display for Refusal {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        let code = serde_json::to_value(self.code).unwrap_or_default();
        write!(f, "{}: {}", code.as_str().unwrap_or("?"), self.reason)
    }
}

impl std::error::Error for Refusal {}
