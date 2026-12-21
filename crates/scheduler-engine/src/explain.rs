//! Explanations: why a slot stayed unfilled (FR-GEN-050) and why a given person wasn't used.

use scheduler_core::{EmployeeId, JobId, Schedule, ShiftId};
use scheduler_rules::{eval_employee, index_schedule, Context, Hit, Severity, Sink, Slot};
use serde::{Deserialize, Serialize};
use std::collections::BTreeMap;

#[cfg(feature = "wasm")]
use tsify::Tsify;

#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
#[cfg_attr(feature = "wasm", derive(Tsify))]
pub struct ReasonCount {
    /// e.g. `SKILL_MISSING`, `ON_LEAVE`, `REST_RULE`, `MAX_HOURS`, `ALREADY_ASSIGNED`.
    pub code: String,
    pub count: u32,
    pub rule_id: Option<String>,
}

#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
#[cfg_attr(feature = "wasm", derive(Tsify))]
pub struct UnfilledReason {
    pub shift: ShiftId,
    pub job: JobId,
    pub missing: u32,
    pub reasons: Vec<ReasonCount>,
}

#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
#[cfg_attr(feature = "wasm", derive(Tsify))]
pub struct Explanation {
    pub eligible: bool,
    /// Plain-language reasons (hard first), empty if the person could take the slot freely.
    pub reasons: Vec<String>,
    pub hard: bool,
}

#[derive(Default)]
struct Hits {
    hard: Vec<(&'static str, Option<u32>, String)>,
    soft: Vec<String>,
    detail: bool,
}

impl Sink for Hits {
    fn hit(&mut self, hit: Hit, message: &dyn Fn() -> String) {
        let msg = if self.detail {
            message()
        } else {
            String::new()
        };
        match hit.severity {
            Severity::Hard => self.hard.push((hit.code, hit.rule, msg)),
            Severity::Soft => self.soft.push(msg),
        }
    }
}

/// Map a hard hit to an FR-GEN-050 reason code.
fn reason_code(code: &str) -> &'static str {
    match code {
        "R-SEQ-01" | "R-SEQ-04" | "R-SEQ-05" => "REST_RULE",
        "R-SEQ-03" | "R-SEQ-07" => "CONSECUTIVE_LIMIT",
        "R-HRS-01" | "R-HRS-04" => "MAX_HOURS",
        "R-FAIR-01" => "WEEKEND_CAP",
        "R-ELG-01" => "EMPLOYEE_TYPE",
        "OVERLAP" | "EFFORT_OVER" | "NOT_COMBINABLE" | "DUPLICATE" => "ALREADY_ASSIGNED",
        _ => "OTHER_RULE",
    }
}

fn trial(ctx: &Context, emp: usize, slots: &[Slot], add: Slot, detail: bool) -> (Hits, Hits) {
    let mut base = Hits {
        detail,
        ..Default::default()
    };
    eval_employee(ctx, emp, slots, &mut base);
    let mut with: Vec<Slot> = slots.to_vec();
    let pos = with.binary_search(&add).unwrap_or_else(|p| p);
    with.insert(pos, add);
    let mut after = Hits {
        detail,
        ..Default::default()
    };
    eval_employee(ctx, emp, &with, &mut after);
    (base, after)
}

struct Ignore;
impl Sink for Ignore {
    fn hit(&mut self, _: Hit, _: &dyn Fn() -> String) {}
}

/// Reason codes for each slot below its minimum.
pub fn unfilled_reasons(ctx: &Context, schedule: &Schedule) -> Vec<UnfilledReason> {
    let (slots, _) = index_schedule(ctx, schedule, &mut Ignore);
    schedule
        .unfilled(&ctx.demand)
        .into_iter()
        .map(|u| {
            let d = ctx.demand_index[&(u.shift, u.job)];
            let add = Slot {
                shift: u.shift.0,
                job: u.job.0,
                effort: ctx.demand[d].effort_pct,
            };
            let mut counts: BTreeMap<(String, Option<String>), u32> = BTreeMap::new();
            for (emp, e) in ctx.data.employees.iter().enumerate() {
                if !e.active || slots[emp].contains(&add) {
                    continue;
                }
                let (code, rule) = match ctx.ineligibility(d, emp) {
                    Err(r) => (r.code().to_string(), None),
                    Ok(()) => {
                        let (base, after) = trial(ctx, emp, &slots[emp], add, false);
                        match after
                            .hard
                            .iter()
                            .find(|h| !base.hard.iter().any(|b| b.0 == h.0 && b.1 == h.1))
                        {
                            Some((c, r, _)) => (
                                reason_code(c).to_string(),
                                r.map(|r| ctx.rules[r as usize].id.clone()),
                            ),
                            None => ("SOFT_TRADEOFF".to_string(), None),
                        }
                    }
                };
                *counts.entry((code, rule)).or_default() += 1;
            }
            let mut reasons: Vec<ReasonCount> = counts
                .into_iter()
                .map(|((code, rule_id), count)| ReasonCount {
                    code,
                    count,
                    rule_id,
                })
                .collect();
            reasons.sort_by(|a, b| b.count.cmp(&a.count).then(a.code.cmp(&b.code)));
            UnfilledReason {
                shift: u.shift,
                job: u.job,
                missing: u.missing,
                reasons,
            }
        })
        .collect()
}

/// Why `employee` isn't (or couldn't be) on `(shift, job)` in this schedule.
pub fn why_not(
    ctx: &Context,
    schedule: &Schedule,
    shift: ShiftId,
    job: JobId,
    employee: EmployeeId,
) -> Option<Explanation> {
    let d = *ctx.demand_index.get(&(shift, job))?;
    let emp = ctx.data.employees.iter().position(|e| e.id == employee)?;
    if let Err(r) = ctx.ineligibility(d, emp) {
        return Some(Explanation {
            eligible: false,
            reasons: vec![format!("Not eligible: {}.", r.code())],
            hard: true,
        });
    }
    let (slots, _) = index_schedule(ctx, schedule, &mut Ignore);
    let add = Slot {
        shift: shift.0,
        job: job.0,
        effort: ctx.demand[d].effort_pct,
    };
    if slots[emp].contains(&add) {
        return Some(Explanation {
            eligible: true,
            reasons: vec!["Already assigned to this slot.".into()],
            hard: false,
        });
    }
    let (base, after) = trial(ctx, emp, &slots[emp], add, true);
    let mut reasons: Vec<String> = after
        .hard
        .iter()
        .filter(|h| !base.hard.iter().any(|b| b.2 == h.2))
        .map(|h| h.2.clone())
        .collect();
    let hard = !reasons.is_empty();
    reasons.extend(after.soft.into_iter().filter(|m| !base.soft.contains(m)));
    Some(Explanation {
        eligible: true,
        reasons,
        hard,
    })
}
