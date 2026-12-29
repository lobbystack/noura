//! The Plan section's view of `GET /v2/account` (sync-v2.md §20): the
//! plan's name, storage against it, a failed payment, and the workspaces
//! you own that went over your plan, named from their profiles.

use std::{borrow::Cow, collections::BTreeMap};

use sync_protocol::messages::{AccountResponse, OwnedState, SubscriptionStatus};
use sync_protocol::types::Id;

use super::{OverPlanEntry, PlanView};
use crate::i18n::Lang;

/// A plan's name, localized for `lang`.
pub fn plan_name_in(plan: &str, lang: Lang) -> &'static str {
    match plan {
        "standard_year" => lang.pick("Standard, yearly", "Standard, annuel", "Estándar, anual"),
        "standard_month" => lang.pick(
            "Standard, monthly",
            "Standard, mensuel",
            "Estándar, mensual",
        ),
        "plus_year" => lang.pick("Plus, yearly", "Plus, annuel", "Plus, anual"),
        "plus_month" => lang.pick("Plus, monthly", "Plus, mensuel", "Plus, mensual"),
        "plus_100gb_year" => lang.pick(
            "Plus 100 GB, yearly",
            "Plus 100 Go, annuel",
            "Plus 100 GB, anual",
        ),
        "plus_100gb_month" => lang.pick(
            "Plus 100 GB, monthly",
            "Plus 100 Go, mensuel",
            "Plus 100 GB, mensual",
        ),
        _ => lang.pick("Free", "Gratuit", "Gratis"),
    }
}

/// `bytes` in decimal units, as plans are sold, localized for `lang`.
pub fn size_in(bytes: u64, lang: Lang) -> String {
    let units = match lang {
        Lang::Fr => [("Go", 1e9), ("Mo", 1e6), ("Ko", 1e3)],
        Lang::En | Lang::Es => [("GB", 1e9), ("MB", 1e6), ("KB", 1e3)],
    };
    for (unit, scale) in units {
        let value = bytes as f64 / scale;
        if value >= 1.0 {
            let text = format!("{value:.1}");
            let text = text.strip_suffix(".0").unwrap_or(&text);
            return format!("{text} {unit}");
        }
    }
    let byte_unit = match lang {
        Lang::Fr => "o",
        Lang::En | Lang::Es => "B",
    };
    format!("{bytes} {byte_unit}")
}

/// A Unix time as a localized long date.
fn date(seconds: u64, lang: Lang) -> String {
    jiff::Timestamp::from_second(i64::try_from(seconds).unwrap_or(i64::MAX))
        .map(|time| {
            let day = time.to_zoned(jiff::tz::TimeZone::UTC).date();
            lang.format_long_date(day.year(), day.month(), day.day())
        })
        .unwrap_or_default()
}

impl PlanView {
    /// The plan's name, such as "Free" or "Plus, yearly".
    pub fn name_in(&self, lang: Lang) -> &'static str {
        plan_name_in(&self.plan, lang)
    }

    /// The storage used against the plan's, in one line.
    pub fn usage_in(&self, lang: Lang) -> String {
        let used = size_in(self.used, lang);
        match self.storage.map(|limit| size_in(limit, lang)) {
            Some(limit) => crate::format_in!(
                lang,
                "{used} of {limit} used",
                "{used} sur {limit} utilisés",
                "{used} de {limit} usados"
            ),
            None => crate::format_in!(lang, "{used} used", "{used} utilisés", "{used} usados"),
        }
    }
}

impl OverPlanEntry {
    /// The workspace's name.
    pub fn name_in(&self, lang: Lang) -> Cow<'_, str> {
        match &self.name {
            Some(name) => super::name_or_id(name, &self.workspace, lang),
            None => lang
                .pick(
                    "A workspace",
                    "Un espace de travail",
                    "Un espacio de trabajo",
                )
                .into(),
        }
    }

    /// The day the server deletes its synced copy.
    pub fn closes_in(&self, lang: Lang) -> String {
        self.closes_at
            .map(|seconds| date(seconds, lang))
            .unwrap_or_default()
    }
}

/// The Plan section for `report`, or `None` on a server that sells no
/// plans. `names` holds each workspace's name from its profile.
pub fn view(report: &AccountResponse, names: &BTreeMap<Id, String>) -> Option<PlanView> {
    if !report.billing {
        return None;
    }
    let over_plan = report
        .workspaces
        .0
        .iter()
        .filter(|w| w.state == OwnedState::OverPlan)
        .map(|w| OverPlanEntry {
            workspace: w.workspace,
            name: names.get(&w.workspace).cloned(),
            closes_at: w.closes_at,
        })
        .collect();
    Some(PlanView {
        plan: report.plan.as_str().to_owned(),
        used: report.used_bytes.saturating_add(report.history_bytes),
        storage: report.storage_bytes,
        past_due: report.status == SubscriptionStatus::PastDue,
        paid: matches!(
            report.status,
            SubscriptionStatus::Active | SubscriptionStatus::PastDue
        ),
        over_plan,
    })
}

/// The workspaces that stay active when you keep `keep` synced: it, then
/// the oldest active ones, as many as the plan keeps (§20, Over plan).
pub fn keeping(report: &AccountResponse, keep: Id) -> Vec<Id> {
    let limit = usize::try_from(report.owned_workspaces).unwrap_or(usize::MAX);
    std::iter::once(keep)
        .chain(
            report
                .workspaces
                .0
                .iter()
                .filter(|w| w.state == OwnedState::Active && w.workspace != keep)
                .map(|w| w.workspace),
        )
        .take(limit)
        .collect()
}

/// Whether the plan or what it allows changed from `before` to `after`:
/// its name, its status, its storage or largest file, or which owned
/// workspaces it keeps active. Usage alone changes nothing.
pub fn limits_changed(before: &AccountResponse, after: &AccountResponse) -> bool {
    let states = |report: &AccountResponse| {
        report
            .workspaces
            .0
            .iter()
            .map(|w| (w.workspace, w.state))
            .collect::<Vec<_>>()
    };
    before.plan != after.plan
        || before.status != after.status
        || before.storage_bytes != after.storage_bytes
        || before.max_file_bytes != after.max_file_bytes
        || before.owned_workspaces != after.owned_workspaces
        || states(before) != states(after)
}

/// Whether the folder that syncs `workspace` holds another view of the
/// plan than `report`, for a workspace the account owns: it waits over
/// plan while the report keeps the workspace active, or the other way
/// round, or it knows another largest file.
pub fn folder_behind(
    report: &AccountResponse,
    workspace: Id,
    over_plan: bool,
    max_file: Option<u64>,
) -> bool {
    report
        .workspaces
        .0
        .iter()
        .find(|w| w.workspace == workspace)
        .is_some_and(|owned| {
            over_plan != (owned.state == OwnedState::OverPlan) || max_file != report.max_file_bytes
        })
}

#[cfg(test)]
mod tests {
    use sync_protocol::codec::{List, Text};
    use sync_protocol::messages::OwnedWorkspace;

    use super::*;

    fn report(billing: bool) -> AccountResponse {
        AccountResponse {
            plan: Text("free".into()),
            status: SubscriptionStatus::Ended,
            period_end: None,
            billing,
            storage_bytes: Some(100_000_000),
            owned_workspaces: 1,
            max_file_bytes: Some(5_000_000),
            members: Some(4),
            upload_bytes_per_day: Some(1_000_000_000),
            download_bytes_per_day: Some(10_000_000_000),
            used_bytes: 12_000_000,
            history_bytes: 345_678,
            uploaded_today: 0,
            downloaded_today: 0,
            workspaces: List(vec![
                OwnedWorkspace {
                    workspace: Id([1; 16]),
                    state: OwnedState::Active,
                    closes_at: None,
                },
                OwnedWorkspace {
                    workspace: Id([2; 16]),
                    state: OwnedState::OverPlan,
                    closes_at: Some(1_803_600_000),
                },
            ]),
        }
    }

    #[test]
    fn the_section_names_the_plan_and_the_read_only_workspaces() {
        assert_eq!(view(&report(false), &BTreeMap::new()), None);
        let names = BTreeMap::from([(Id([2; 16]), "Garden".to_owned())]);
        let plan = view(&report(true), &names).expect("a plan");
        assert!(!plan.paid && !plan.past_due);
        assert_eq!(plan.over_plan.len(), 1);
        for (lang, name, usage, closes) in [
            (
                Lang::En,
                "Free",
                "12.3 MB of 100 MB used",
                "February 26, 2027",
            ),
            (
                Lang::Fr,
                "Gratuit",
                "12.3 Mo sur 100 Mo utilisés",
                "26 février 2027",
            ),
            (
                Lang::Es,
                "Gratis",
                "12.3 MB de 100 MB usados",
                "26 de febrero de 2027",
            ),
        ] {
            assert_eq!(plan.name_in(lang), name);
            assert_eq!(plan.usage_in(lang), usage);
            assert_eq!(plan.over_plan[0].name_in(lang), "Garden");
            assert_eq!(plan.over_plan[0].closes_in(lang), closes);
        }
    }

    #[test]
    fn keeping_a_workspace_lets_the_newest_active_one_go() {
        assert_eq!(keeping(&report(true), Id([2; 16])), vec![Id([2; 16])]);
        let mut plus = report(true);
        plus.owned_workspaces = 2;
        assert_eq!(keeping(&plus, Id([2; 16])), vec![Id([2; 16]), Id([1; 16])]);
    }

    #[test]
    fn a_new_plan_or_workspace_state_is_a_change_and_usage_is_not() {
        let before = report(true);
        let mut used = report(true);
        used.used_bytes += 1;
        used.uploaded_today = 9;
        assert!(!limits_changed(&before, &used));
        let mut upgraded = report(true);
        upgraded.plan = Text("plus_year".into());
        upgraded.status = SubscriptionStatus::Active;
        assert!(limits_changed(&before, &upgraded));
        let mut kept = report(true);
        kept.workspaces.0[1].state = OwnedState::Active;
        assert!(limits_changed(&before, &kept));
        let mut larger = report(true);
        larger.max_file_bytes = Some(50_000_000);
        assert!(limits_changed(&before, &larger));
    }

    #[test]
    fn a_folder_that_waits_over_plan_while_the_report_keeps_it_active_is_behind() {
        let report = report(true);
        let active = Id([1; 16]);
        assert!(!folder_behind(&report, active, false, Some(5_000_000)));
        assert!(folder_behind(&report, active, true, Some(5_000_000)));
        assert!(folder_behind(&report, active, false, None));
        assert!(!folder_behind(&report, Id([2; 16]), true, Some(5_000_000)));
        assert!(
            !folder_behind(&report, Id([9; 16]), true, None),
            "another owner's workspace"
        );
    }
}
