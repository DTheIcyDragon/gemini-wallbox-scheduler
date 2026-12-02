use chrono::{DateTime, Datelike, Duration, NaiveTime, Timelike, Utc, Weekday};
use chrono_tz::Tz;

use crate::models::{
    ActiveRuleRef, DwoSetting, EffectiveTarget, FallbackProfileDto, FieldSource, OneOffScheduleDto,
    WeeklyScheduleDto,
};

pub fn parse_timezone(tz_name: &str) -> Tz {
    tz_name
        .trim()
        .parse::<Tz>()
        .unwrap_or(chrono_tz::Europe::Berlin)
}

fn weekday_bit(wd: Weekday) -> i32 {
    match wd {
        Weekday::Mon => 1 << 0,
        Weekday::Tue => 1 << 1,
        Weekday::Wed => 1 << 2,
        Weekday::Thu => 1 << 3,
        Weekday::Fri => 1 << 4,
        Weekday::Sat => 1 << 5,
        Weekday::Sun => 1 << 6,
    }
}

pub fn weekly_rule_active_at(rule: &WeeklyScheduleDto, local_dt: DateTime<Tz>) -> bool {
    if !rule.enabled || rule.days_mask <= 0 || rule.start_minute == rule.end_minute {
        return false;
    }

    let minute_of_day = (local_dt.hour() * 60 + local_dt.minute()) as i32;
    let today_bit = weekday_bit(local_dt.weekday());

    if rule.start_minute < rule.end_minute {
        (rule.days_mask & today_bit) != 0
            && minute_of_day >= rule.start_minute
            && minute_of_day < rule.end_minute
    } else {
        // Über-Mitternacht-Fenster (z. B. 22:00 - 06:00)
        let evening_match =
            (rule.days_mask & today_bit) != 0 && minute_of_day >= rule.start_minute;
        let prev_bit = weekday_bit(local_dt.weekday().pred());
        let morning_match =
            (rule.days_mask & prev_bit) != 0 && minute_of_day < rule.end_minute;
        evening_match || morning_match
    }
}

pub fn one_off_rule_active_at(rule: &OneOffScheduleDto, now_utc: DateTime<Utc>) -> bool {
    if !rule.enabled {
        return false;
    }
    let Ok(start) = DateTime::parse_from_rfc3339(&rule.start_at) else {
        return false;
    };
    let Ok(end) = DateTime::parse_from_rfc3339(&rule.end_at) else {
        return false;
    };
    let start_utc = start.with_timezone(&Utc);
    let end_utc = end.with_timezone(&Utc);
    start_utc <= now_utc && now_utc < end_utc
}

pub fn resolve_effective_target(
    now_utc: DateTime<Utc>,
    tz: Tz,
    fallback: &FallbackProfileDto,
    weekly: &[WeeklyScheduleDto],
    one_off: &[OneOffScheduleDto],
) -> EffectiveTarget {
    let mut target = EffectiveTarget::default();

    let fallback_src = FieldSource {
        kind: "fallback".to_string(),
        id: None,
        name: "Standardprofil".to_string(),
        updated_at: fallback.updated_at.clone(),
    };

    if fallback.amp.is_some() {
        target.amp = fallback.amp;
        target.amp_source = Some(fallback_src.clone());
    }
    if fallback.psm.is_some() {
        target.psm = fallback.psm;
        target.psm_source = Some(fallback_src.clone());
    }
    if fallback.frc.is_some() {
        target.frc = fallback.frc;
        target.frc_source = Some(fallback_src.clone());
    }
    if fallback.dwo != DwoSetting::Inherit {
        target.dwo = fallback.dwo.clone();
        target.dwo_source = Some(fallback_src);
    }

    let local_now = now_utc.with_timezone(&tz);

    let mut active_weekly: Vec<&WeeklyScheduleDto> = weekly
        .iter()
        .filter(|w| weekly_rule_active_at(w, local_now))
        .collect();
    active_weekly.sort_by_key(|w| (w.priority, w.id));

    for w in active_weekly {
        target.active_rules.push(ActiveRuleRef {
            kind: "weekly".to_string(),
            id: Some(w.id),
            name: w.name.clone(),
            color: w.color.clone(),
        });
        let src = FieldSource {
            kind: "weekly".to_string(),
            id: Some(w.id),
            name: w.name.clone(),
            updated_at: w.updated_at.clone(),
        };
        if let Some(amp) = w.amp {
            target.amp = Some(amp);
            target.amp_source = Some(src.clone());
        }
        if let Some(psm) = w.psm {
            target.psm = Some(psm);
            target.psm_source = Some(src.clone());
        }
        if let Some(frc) = w.frc {
            target.frc = Some(frc);
            target.frc_source = Some(src.clone());
        }
        if w.dwo != DwoSetting::Inherit {
            target.dwo = w.dwo.clone();
            target.dwo_source = Some(src);
        }
    }

    let mut active_one_off: Vec<&OneOffScheduleDto> = one_off
        .iter()
        .filter(|o| one_off_rule_active_at(o, now_utc))
        .collect();
    active_one_off.sort_by_key(|o| (o.priority, o.id));

    for o in active_one_off {
        target.active_rules.push(ActiveRuleRef {
            kind: "one_off".to_string(),
            id: Some(o.id),
            name: o.name.clone(),
            color: o.color.clone(),
        });
        let src = FieldSource {
            kind: "one_off".to_string(),
            id: Some(o.id),
            name: o.name.clone(),
            updated_at: o.updated_at.clone(),
        };
        if let Some(amp) = o.amp {
            target.amp = Some(amp);
            target.amp_source = Some(src.clone());
        }
        if let Some(psm) = o.psm {
            target.psm = Some(psm);
            target.psm_source = Some(src.clone());
        }
        if let Some(frc) = o.frc {
            target.frc = Some(frc);
            target.frc_source = Some(src.clone());
        }
        if o.dwo != DwoSetting::Inherit {
            target.dwo = o.dwo.clone();
            target.dwo_source = Some(src);
        }
    }

    target.sync_key = compute_sync_key(&target);
    target
}

fn source_sig(src: &Option<FieldSource>) -> String {
    match src {
        None => "none".to_string(),
        Some(s) => format!(
            "{}:{}:{}",
            s.kind,
            s.id.map(|i| i.to_string()).unwrap_or_else(|| "-".to_string()),
            s.updated_at
        ),
    }
}

fn compute_sync_key(target: &EffectiveTarget) -> String {
    let dwo_str = match &target.dwo {
        DwoSetting::Inherit => "inherit".to_string(),
        DwoSetting::Unlimited => "unlimited".to_string(),
        DwoSetting::Limit { kwh } => format!("limit:{:.3}", kwh),
    };
    format!(
        "amp={:?}[{}]|psm={:?}[{}]|frc={:?}[{}]|dwo={}[{}]",
        target.amp,
        source_sig(&target.amp_source),
        target.psm,
        source_sig(&target.psm_source),
        target.frc,
        source_sig(&target.frc_source),
        dwo_str,
        source_sig(&target.dwo_source),
    )
}

fn local_minute_to_utc(date: chrono::NaiveDate, minute: i32, tz: Tz) -> Option<DateTime<Utc>> {
    let (target_date, target_minute) = if minute >= 1440 {
        (date.succ_opt()?, minute - 1440)
    } else {
        (date, minute)
    };
    let h = (target_minute / 60) as u32;
    let m = (target_minute % 60) as u32;
    let time = NaiveTime::from_hms_opt(h, m, 0)?;
    let naive_dt = target_date.and_time(time);
    naive_dt
        .and_local_timezone(tz)
        .earliest()
        .map(|dt| dt.with_timezone(&Utc))
}

pub fn compute_next_transition(
    now_utc: DateTime<Utc>,
    tz: Tz,
    weekly: &[WeeklyScheduleDto],
    one_off: &[OneOffScheduleDto],
) -> Option<DateTime<Utc>> {
    let horizon = now_utc + Duration::days(8);
    let mut candidates: Vec<DateTime<Utc>> = Vec::new();

    for o in one_off.iter().filter(|o| o.enabled) {
        if let Ok(s) = DateTime::parse_from_rfc3339(&o.start_at) {
            let s_utc = s.with_timezone(&Utc);
            if s_utc > now_utc && s_utc <= horizon {
                candidates.push(s_utc);
            }
        }
        if let Ok(e) = DateTime::parse_from_rfc3339(&o.end_at) {
            let e_utc = e.with_timezone(&Utc);
            if e_utc > now_utc && e_utc <= horizon {
                candidates.push(e_utc);
            }
        }
    }

    let today_local = now_utc.with_timezone(&tz).date_naive();
    for w in weekly.iter().filter(|w| w.enabled && w.days_mask > 0 && w.start_minute != w.end_minute) {
        for offset in -1..=8 {
            let Some(day) = today_local.checked_add_signed(Duration::days(offset)) else {
                continue;
            };
            let bit = weekday_bit(day.weekday());
            if (w.days_mask & bit) == 0 {
                continue;
            }
            if let Some(start_utc) = local_minute_to_utc(day, w.start_minute, tz) {
                if start_utc > now_utc && start_utc <= horizon {
                    candidates.push(start_utc);
                }
            }
            let end_utc = if w.start_minute < w.end_minute {
                local_minute_to_utc(day, w.end_minute, tz)
            } else {
                day.succ_opt()
                    .and_then(|next_day| local_minute_to_utc(next_day, w.end_minute, tz))
            };
            if let Some(end_utc) = end_utc {
                if end_utc > now_utc && end_utc <= horizon {
                    candidates.push(end_utc);
                }
            }
        }
    }

    candidates.into_iter().min()
}

#[cfg(test)]
mod tests {
    use super::*;
    use chrono::TimeZone;

    fn sample_fallback() -> FallbackProfileDto {
        FallbackProfileDto {
            amp: Some(16),
            psm: Some(2),
            frc: Some(0),
            dwo: DwoSetting::Unlimited,
            updated_at: "2026-12-01T00:00:00Z".to_string(),
        }
    }

    fn make_weekly(
        id: i64,
        name: &str,
        priority: i32,
        days_mask: i32,
        start_minute: i32,
        end_minute: i32,
    ) -> WeeklyScheduleDto {
        WeeklyScheduleDto {
            id,
            name: name.to_string(),
            enabled: true,
            priority,
            color: "#3b82f6".to_string(),
            days_mask,
            start_minute,
            end_minute,
            amp: None,
            psm: None,
            frc: None,
            dwo: DwoSetting::Inherit,
            created_at: "2026-12-01T00:00:00Z".to_string(),
            updated_at: "2026-12-01T00:00:00Z".to_string(),
        }
    }

    #[test]
    fn resolves_fallback_when_no_rules_active() {
        let tz = chrono_tz::Europe::Berlin;
        let now = tz.with_ymd_and_hms(2026, 12, 2, 12, 0, 0).unwrap().with_timezone(&Utc);
        let target = resolve_effective_target(now, tz, &sample_fallback(), &[], &[]);

        assert_eq!(target.amp, Some(16));
        assert_eq!(target.psm, Some(2));
        assert_eq!(target.frc, Some(0));
        assert_eq!(target.dwo, DwoSetting::Unlimited);
        assert!(target.active_rules.is_empty());
        assert_eq!(target.amp_source.unwrap().kind, "fallback");
    }

    #[test]
    fn merges_weekly_priority_and_one_off_layers() {
        let tz = chrono_tz::Europe::Berlin;
        // 2026-12-02 ist ein Mittwoch (Bit 2 = 4)
        let now = tz.with_ymd_and_hms(2026, 12, 2, 14, 0, 0).unwrap().with_timezone(&Utc);

        let mut low_prio = make_weekly(1, "PV-Fenster", 10, 1 << 2, 8 * 60, 17 * 60);
        low_prio.amp = Some(8);
        low_prio.psm = Some(1);

        let mut high_prio = make_weekly(2, "Mittags-Boost", 20, 1 << 2, 13 * 60, 15 * 60);
        high_prio.amp = Some(14); // überschreibt nur amp, psm bleibt 1 vom PV-Fenster!

        let one_off = OneOffScheduleDto {
            id: 5,
            name: "Langstrecke Limit".to_string(),
            enabled: true,
            priority: 100,
            color: "#f59e0b".to_string(),
            start_at: "2026-12-02T12:00:00Z".to_string(),
            end_at: "2026-12-02T18:00:00Z".to_string(),
            amp: None,
            psm: None,
            frc: Some(2),
            dwo: DwoSetting::Limit { kwh: 25.0 },
            created_at: "2026-12-01T00:00:00Z".to_string(),
            updated_at: "2026-12-01T00:00:00Z".to_string(),
        };

        let target = resolve_effective_target(
            now,
            tz,
            &sample_fallback(),
            &[high_prio, low_prio],
            &[one_off],
        );

        assert_eq!(target.amp, Some(14));
        assert_eq!(target.amp_source.unwrap().name, "Mittags-Boost");
        assert_eq!(target.psm, Some(1));
        assert_eq!(target.psm_source.unwrap().name, "PV-Fenster");
        assert_eq!(target.frc, Some(2));
        assert_eq!(target.frc_source.unwrap().name, "Langstrecke Limit");
        assert_eq!(target.dwo, DwoSetting::Limit { kwh: 25.0 });
        assert_eq!(target.dwo_source.unwrap().name, "Langstrecke Limit");
    }

    #[test]
    fn handles_overnight_window_including_sunday_to_monday() {
        let tz = chrono_tz::Europe::Berlin;
        // Sonntag 2026-12-06 (Bit 6 = 64), 22:00 - 06:00
        let mut sunday_night = make_weekly(10, "Sonntagnacht", 10, 1 << 6, 22 * 60, 6 * 60);
        sunday_night.amp = Some(10);

        // Sonntag 22:30 -> aktiv
        let sun_evening = tz.with_ymd_and_hms(2026, 12, 6, 22, 30, 0).unwrap().with_timezone(&Utc);
        let t1 = resolve_effective_target(sun_evening, tz, &sample_fallback(), &[sunday_night.clone()], &[]);
        assert_eq!(t1.amp, Some(10));

        // Montag 05:59 -> noch aktiv
        let mon_early = tz.with_ymd_and_hms(2026, 12, 7, 5, 59, 0).unwrap().with_timezone(&Utc);
        let t2 = resolve_effective_target(mon_early, tz, &sample_fallback(), &[sunday_night.clone()], &[]);
        assert_eq!(t2.amp, Some(10));

        // Montag 06:00 -> nicht mehr aktiv (Standardprofil greift)
        let mon_six = tz.with_ymd_and_hms(2026, 12, 7, 6, 0, 0).unwrap().with_timezone(&Utc);
        let t3 = resolve_effective_target(mon_six, tz, &sample_fallback(), &[sunday_night], &[]);
        assert_eq!(t3.amp, Some(16));
    }

    #[test]
    fn ignores_disabled_rules() {
        let tz = chrono_tz::Europe::Berlin;
        let now = tz.with_ymd_and_hms(2026, 12, 2, 10, 0, 0).unwrap().with_timezone(&Utc);
        let mut w = make_weekly(1, "Deaktiviert", 10, 127, 0, 1440);
        w.enabled = false;
        w.amp = Some(6);

        let target = resolve_effective_target(now, tz, &sample_fallback(), &[w], &[]);
        assert_eq!(target.amp, Some(16));
        assert!(target.active_rules.is_empty());
    }

    #[test]
    fn computes_next_transition_across_weekly_and_one_off() {
        let tz = chrono_tz::Europe::Berlin;
        let now = tz.with_ymd_and_hms(2026, 12, 2, 13, 0, 0).unwrap().with_timezone(&Utc);

        let w = make_weekly(1, "Abend", 10, 1 << 2, 18 * 60, 22 * 60);
        let one_off = OneOffScheduleDto {
            id: 1,
            name: "Kurztermin".to_string(),
            enabled: true,
            priority: 100,
            color: "#f59e0b".to_string(),
            start_at: tz.with_ymd_and_hms(2026, 12, 2, 15, 30, 0).unwrap().with_timezone(&Utc).to_rfc3339(),
            end_at: tz.with_ymd_and_hms(2026, 12, 2, 16, 30, 0).unwrap().with_timezone(&Utc).to_rfc3339(),
            amp: Some(12),
            psm: None,
            frc: None,
            dwo: DwoSetting::Inherit,
            created_at: "2026-12-01T00:00:00Z".to_string(),
            updated_at: "2026-12-01T00:00:00Z".to_string(),
        };

        let next = compute_next_transition(now, tz, &[w], &[one_off]).unwrap();
        let expected = tz.with_ymd_and_hms(2026, 12, 2, 15, 30, 0).unwrap().with_timezone(&Utc);
        assert_eq!(next, expected);
    }
}
