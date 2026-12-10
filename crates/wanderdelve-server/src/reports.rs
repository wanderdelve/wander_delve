//! Problem reports (`POST /reports`): a player files one from play, with what kind it is, a note,
//! what the app knew of the game then, and a screenshot. The Game's host reads them in Manage.

use axum::Json;
use axum::extract::{Query, State};
use axum::http::{HeaderMap, StatusCode};
use base64::Engine;
use wanderdelve_combat::Time;
use wanderdelve_protocol::create::{Filed, ProblemReport, REPORT_KINDS};
use wanderdelve_saves::Report;

use crate::AppState;
use crate::create::ListQuery;

/// The longest a note may be, the most of the rest of the details, and the biggest screenshot.
pub const MAX_NOTE: usize = 4000;
pub const MAX_DETAIL: usize = 16 << 10;
pub const MAX_SCREENSHOT: usize = 1 << 20;
/// The most reports a player may file in an hour.
pub const PER_HOUR: i64 = 20;

pub async fn post(
    State(state): State<AppState>,
    headers: HeaderMap,
    Query(q): Query<ListQuery>,
    Json(sent): Json<ProblemReport>,
) -> Result<Json<Filed>, (StatusCode, String)> {
    let player = crate::create::player(&state, &headers, &q.player).await?;
    let (report, screenshot) = check(&player, sent).map_err(|e| (StatusCode::UNPROCESSABLE_ENTITY, e))?;
    let id = state
        .saver
        .file_report(report, screenshot, PER_HOUR)
        .await
        .map_err(|e| (StatusCode::TOO_MANY_REQUESTS, e))?;
    Ok(Json(Filed {
        id,
        error: String::new(),
    }))
}

/// The report to file from what `player` sent, with its screenshot, or why it won't be filed.
pub fn check(player: &str, sent: ProblemReport) -> Result<(Report, Option<Vec<u8>>), String> {
    if !REPORT_KINDS.contains(&sent.kind.as_str()) {
        return Err(format!("a report is one of {}", REPORT_KINDS.join(", ")));
    }
    if sent.note.trim().is_empty() {
        return Err("say what went wrong".into());
    }
    if sent.note.chars().count() > MAX_NOTE {
        return Err(format!("a note is {MAX_NOTE} characters at most"));
    }
    let details = [
        &sent.build,
        &sent.world,
        &sent.release,
        &sent.place,
        &sent.camera,
        &sent.target,
        &sent.log,
    ];
    if details.iter().map(|d| d.len()).sum::<usize>() > MAX_DETAIL {
        return Err("that report's details are too long".into());
    }
    let screenshot = if sent.screenshot.is_empty() {
        None
    } else {
        let bytes = base64::engine::general_purpose::STANDARD
            .decode(&sent.screenshot)
            .map_err(|_| "that screenshot doesn't read".to_string())?;
        if bytes.len() > MAX_SCREENSHOT {
            return Err("that screenshot is too big".into());
        }
        if !bytes.starts_with(&[0xFF, 0xD8, 0xFF]) {
            return Err("a screenshot is a JPEG".into());
        }
        Some(bytes)
    };
    let report = Report {
        filed_at: crate::stamps::now(),
        player: player.trim().to_string(),
        character: sent.character,
        kind: sent.kind,
        note: sent.note.trim().to_string(),
        build: sent.build,
        world: sent.world,
        release: sent.release,
        place: sent.place,
        facing: if sent.facing.is_finite() { sent.facing } else { 0.0 },
        camera: sent.camera,
        target: sent.target,
        log: sent.log,
        ..Report::default()
    };
    Ok((report, screenshot))
}

/// An hour before `at`, stamped as the save file keeps times.
pub fn hour_before(at: &str) -> String {
    let t = crate::stamps::parse_stamp(at).unwrap_or(Time(0));
    crate::stamps::stamp(Time(t.0 - 3_600_000_000_000))
}

#[cfg(test)]
mod tests {
    use super::*;

    fn sent() -> ProblemReport {
        ProblemReport {
            kind: "bug".into(),
            note: " fell through the floor ".into(),
            facing: 1.0,
            ..ProblemReport::default()
        }
    }

    #[test]
    fn a_report_is_checked_and_trimmed() {
        let (report, shot) = check(" Nev ", sent()).unwrap();
        assert_eq!(
            (report.player.as_str(), report.note.as_str()),
            ("Nev", "fell through the floor")
        );
        assert_eq!(shot, None);

        let bad = |r: ProblemReport| check("Nev", r).unwrap_err();
        assert!(
            bad(ProblemReport {
                kind: "rant".into(),
                ..sent()
            })
            .starts_with("a report is one of")
        );
        assert_eq!(
            bad(ProblemReport {
                note: "  ".into(),
                ..sent()
            }),
            "say what went wrong"
        );
        assert_eq!(
            bad(ProblemReport {
                note: "x".repeat(MAX_NOTE + 1),
                ..sent()
            }),
            format!("a note is {MAX_NOTE} characters at most")
        );
        assert_eq!(
            bad(ProblemReport {
                log: "x".repeat(MAX_DETAIL + 1),
                ..sent()
            }),
            "that report's details are too long"
        );
        assert_eq!(
            bad(ProblemReport {
                screenshot: "!!".into(),
                ..sent()
            }),
            "that screenshot doesn't read"
        );
        let png = base64::engine::general_purpose::STANDARD.encode(b"\x89PNG");
        assert_eq!(
            bad(ProblemReport {
                screenshot: png,
                ..sent()
            }),
            "a screenshot is a JPEG"
        );
    }

    #[test]
    fn a_jpeg_screenshot_comes_through_and_odd_facings_are_zero() {
        let jpeg = base64::engine::general_purpose::STANDARD.encode(b"\xFF\xD8\xFFjpeg");
        let (report, shot) = check(
            "Nev",
            ProblemReport {
                screenshot: jpeg,
                facing: f64::NAN,
                ..sent()
            },
        )
        .unwrap();
        assert_eq!(shot.as_deref(), Some(&b"\xFF\xD8\xFFjpeg"[..]));
        assert_eq!(report.facing, 0.0);
    }

    #[test]
    fn an_hour_before_is_stamped() {
        assert_eq!(hour_before("2026-12-10T10:30:00Z"), "2026-12-10T09:30:00Z");
    }
}
