//! Rule resolution (FR-RUL-001/002) and contradiction detection (FR-RUL-004).

use crate::model::{Filter, Rule, RuleKind, Scope, Severity};
use scheduler_core::{Dataset, Employee};
use serde::{Deserialize, Serialize};

#[cfg(feature = "wasm")]
use tsify::Tsify;

/// A problem with the rule set. `blocking` issues stop a run.
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
#[cfg_attr(feature = "wasm", derive(Tsify))]
pub struct RuleIssue {
    pub rule_ids: Vec<String>,
    pub message: String,
    pub blocking: bool,
}

/// Does the rule's scope and filter select this employee?
pub fn applies_to(rule: &Rule, e: &Employee, data: &Dataset) -> bool {
    let scope_ok = match &rule.scope {
        // Facility isn't modeled on departments yet; facility rules apply workspace-wide.
        Scope::Organization | Scope::Facility(_) => true,
        Scope::Department(d) => d == &data.department.code,
        Scope::EmployeeType(t) => t == &e.employee_type,
        Scope::Employee(n) => n == &e.number,
    };
    scope_ok && filter_selects(&rule.filter, e)
}

fn filter_selects(f: &Filter, e: &Employee) -> bool {
    f.role.as_ref().is_none_or(|r| e.has_role(r))
        && f.skill
            .as_ref()
            .is_none_or(|s| e.skill_level(&s.skill).is_some_and(|l| l >= s.level))
        && f.level.as_ref().is_none_or(|l| &e.level == l)
}

/// Rules that override each other share a key: the catalog type plus the filter (and, for
/// kinds with an identifying parameter, that parameter).
fn override_key(r: &Rule) -> (String, Filter, String) {
    let discriminator = match &r.kind {
        RuleKind::SkillMix { skill, .. } => skill.clone(),
        RuleKind::LevelPresence { level, .. } => level.clone(),
        RuleKind::EmployeeTypeRestriction { employee_type, .. } => employee_type.clone(),
        RuleKind::MaxHours { window, .. }
        | RuleKind::MinHours { window, .. }
        | RuleKind::MaxShifts { window, .. }
        | RuleKind::MinShifts { window, .. } => format!("{window:?}"),
        RuleKind::ForbiddenSequence {
            from_tag, to_tag, ..
        } => format!("{from_tag}->{to_tag}"),
        RuleKind::MaxConsecutiveTag { tag, .. } => tag.clone(),
        _ => String::new(),
    };
    (
        r.kind.type_id().to_string(),
        r.filter.clone(),
        discriminator,
    )
}

/// Effective rule indices for an employee: for each override key, the enabled rule with the most
/// specific scope (later rules win ties). Shift-level (coverage) rules are excluded.
pub fn effective_rules(
    rules: &[Rule],
    e: &Employee,
    data: &Dataset,
    on: chrono::NaiveDate,
) -> Vec<usize> {
    let mut best: Vec<(usize, (String, Filter, String))> = Vec::new();
    for (i, r) in rules.iter().enumerate() {
        if r.kind.is_shift_level() || !r.active_on(on) || !applies_to(r, e, data) {
            continue;
        }
        let key = override_key(r);
        match best.iter_mut().find(|(_, k)| *k == key) {
            Some(slot) if rules[slot.0].scope.specificity() <= r.scope.specificity() => slot.0 = i,
            Some(_) => {}
            None => best.push((i, key)),
        }
    }
    best.into_iter().map(|(i, _)| i).collect()
}

/// Shift-level coverage rules that apply to this department.
pub fn shift_rules(rules: &[Rule], data: &Dataset, on: chrono::NaiveDate) -> Vec<usize> {
    rules
        .iter()
        .enumerate()
        .filter(|(_, r)| r.kind.is_shift_level() && r.active_on(on))
        .filter(|(_, r)| match &r.scope {
            Scope::Department(d) => d == &data.department.code,
            Scope::Organization | Scope::Facility(_) => true,
            _ => false,
        })
        .map(|(i, _)| i)
        .collect()
}

/// Validate parameters, mandatory-rule strictness and contradictions (FR-RUL-002/004).
pub fn validate_rules(rules: &[Rule], data: &Dataset, on: chrono::NaiveDate) -> Vec<RuleIssue> {
    let mut issues = Vec::new();
    let mut seen = std::collections::HashSet::new();
    for r in rules {
        if !seen.insert(&r.id) {
            issues.push(RuleIssue {
                rule_ids: vec![r.id.clone()],
                message: format!("Duplicate rule id `{}`.", r.id),
                blocking: true,
            });
        }
        if let Err(e) = r.validate() {
            issues.push(RuleIssue {
                rule_ids: vec![r.id.clone()],
                message: format!("{} ({}): {e}", r.id, r.kind.type_id()),
                blocking: true,
            });
        }
        if r.mandatory && !matches!(r.scope, Scope::Organization | Scope::Facility(_)) {
            issues.push(RuleIssue {
                rule_ids: vec![r.id.clone()],
                message: format!(
                    "{}: only organization or facility rules can be mandatory.",
                    r.id
                ),
                blocking: false,
            });
        }
    }
    // Looser overrides of mandatory rules.
    for m in rules.iter().filter(|r| r.mandatory && r.enabled) {
        for o in rules
            .iter()
            .filter(|o| o.enabled && o.id != m.id && o.scope.specificity() > m.scope.specificity())
        {
            if override_key(o) == override_key(m)
                && o.kind.at_least_as_strict_as(&m.kind) == Some(false)
            {
                issues.push(RuleIssue {
                    rule_ids: vec![o.id.clone(), m.id.clone()],
                    message: format!(
                        "{} loosens mandatory rule {} ({}); overrides may only be stricter.",
                        o.id,
                        m.id,
                        m.kind.type_id()
                    ),
                    blocking: true,
                });
            }
        }
    }
    // Contradictions within each employee's effective rules (deduplicated by message).
    let mut msgs = std::collections::HashSet::new();
    for e in &data.employees {
        let eff = effective_rules(rules, e, data, on);
        let hard: Vec<&Rule> = eff
            .iter()
            .map(|&i| &rules[i])
            .filter(|r| r.severity == Severity::Hard)
            .collect();
        for a in &hard {
            for b in &hard {
                let clash = match (&a.kind, &b.kind) {
                    (
                        RuleKind::MinHours {
                            hours: lo,
                            window: w1,
                        },
                        RuleKind::MaxHours {
                            hours: hi,
                            window: w2,
                        },
                    ) => w1 == w2 && lo > hi,
                    (
                        RuleKind::MinShifts {
                            count: lo,
                            window: w1,
                        },
                        RuleKind::MaxShifts {
                            count: hi,
                            window: w2,
                        },
                    ) => w1 == w2 && lo > hi,
                    _ => false,
                };
                if clash {
                    let message = format!(
                        "{} requires more than {} allows (e.g. for {}).",
                        a.id, b.id, e.name
                    );
                    if msgs.insert((a.id.clone(), b.id.clone())) {
                        issues.push(RuleIssue {
                            rule_ids: vec![a.id.clone(), b.id.clone()],
                            message,
                            blocking: true,
                        });
                    }
                }
            }
        }
    }
    issues
}
