//! Keeps the menu bar icon current: a dot while Claude works, and how much of the 5-hour limit is used.

use axum::{extract::State, routing::put, Json, Router};
use serde::{Deserialize, Serialize};
use std::time::Duration;
use tauri::{image::Image, tray::TrayIcon};
use tokio::sync::Notify;
use tokio_rusqlite::{rusqlite, Connection};

use crate::error::AppError;
use crate::server::AppState;
use crate::{limits, today};

/// How the 5-hour limit is shown next to the icon
#[derive(Serialize, Deserialize, Clone, Copy, Debug, PartialEq, Default)]
#[serde(rename_all = "lowercase")]
pub enum LimitStyle {
    #[default]
    Percent,
    Bar,
    None,
}

impl LimitStyle {
    fn name(self) -> &'static str {
        match self {
            Self::Percent => "percent",
            Self::Bar => "bar",
            Self::None => "none",
        }
    }

    pub fn from_name(name: &str) -> Self {
        [Self::Bar, Self::None].into_iter().find(|s| s.name() == name).unwrap_or_default()
    }
}

static STYLE_CHANGED: Notify = Notify::const_new();

pub fn routes() -> Router<AppState> {
    Router::new().route("/api/settings/menu-bar", put(set_style))
}

#[derive(Deserialize)]
struct StyleBody {
    limit: LimitStyle,
}

async fn set_style(State(state): State<AppState>, Json(body): Json<StyleBody>) -> Result<Json<LimitStyle>, AppError> {
    state
        .db
        .call(move |conn| conn.execute("UPDATE settings SET menu_bar_limit = ?1 WHERE id = 1", [body.limit.name()]))
        .await?;
    STYLE_CHANGED.notify_one();
    crate::websocket::broadcast_event(&state, "settings:changed", None);
    Ok(Json(body.limit))
}

fn read_style(conn: &rusqlite::Connection) -> LimitStyle {
    conn.query_row("SELECT menu_bar_limit FROM settings WHERE id = 1", [], |r| r.get::<_, String>(0))
        .map_or_else(|_| LimitStyle::default(), |name| LimitStyle::from_name(&name))
}

const BAR_GAP: u32 = 4;
const BAR_WIDTH: u32 = 11;
const BAR_TOP: u32 = 4;
const BAR_HEIGHT: u32 = 36;

/// The icon with a vertical bar on its right, filled from the bottom. Only opacity counts in a menu bar icon.
fn with_bar(icon: &Image, percent: i64) -> Image<'static> {
    let (width, height) = (icon.width() + BAR_GAP + BAR_WIDTH, icon.height());
    let mut rgba = vec![0; (width * height * 4) as usize];
    for (from, to) in icon.rgba().chunks_exact((icon.width() * 4) as usize).zip(rgba.chunks_exact_mut((width * 4) as usize)) {
        to[..from.len()].copy_from_slice(from);
    }
    let filled = (percent.clamp(0, 100) as f32 / 100.0 * BAR_HEIGHT as f32).round() as u32;
    let radius = BAR_WIDTH as f32 / 2.0;
    for y in 0..BAR_HEIGHT {
        for x in 0..BAR_WIDTH {
            // Distance to the line between the centres of the two round ends
            let (cx, cy) = (x as f32 + 0.5, y as f32 + 0.5);
            let away = (cx - radius).hypot(cy - cy.clamp(radius, BAR_HEIGHT as f32 - radius));
            let cover = (radius - away + 0.5).clamp(0.0, 1.0);
            let opacity = if y >= BAR_HEIGHT - filled { 255.0 } else { 90.0 };
            let at = ((BAR_TOP + y) * width + icon.width() + BAR_GAP + x) * 4 + 3;
            rgba[at as usize] = (cover * opacity) as u8;
        }
    }
    Image::new_owned(rgba, width, height)
}

/// Runs as long as the app
pub async fn keep_current(tray: TrayIcon, db: Connection) -> tauri::Result<()> {
    let idle = Image::from_bytes(include_bytes!("../icons/tray-icon.png"))?;
    let busy = Image::from_bytes(include_bytes!("../icons/tray-icon-working.png"))?;
    let mut shown = (false, None, LimitStyle::None);
    let mut every = tokio::time::interval(Duration::from_secs(3));
    loop {
        tokio::select! {
            _ = every.tick() => {}
            _ = STYLE_CHANGED.notified() => {}
        }
        // A failed read keeps what is shown
        let (working, style) = db
            .call(|conn| Ok::<_, rusqlite::Error>((today::any_working(conn)?, read_style(conn))))
            .await
            .unwrap_or((shown.0, shown.2));
        let used = limits::current_session().await;
        if (working, used, style) == shown {
            continue;
        }
        let icon = if working { &busy } else { &idle };
        tray.set_icon_templated(Some(match used {
            Some(percent) if style == LimitStyle::Bar => with_bar(icon, percent),
            _ => icon.clone(),
        }))?;
        tray.set_title(used.filter(|_| style == LimitStyle::Percent).map(|p| format!("{p}%")))?;
        let parts = [
            Some("Cowboy".to_string()),
            working.then(|| "Claude is working".to_string()),
            used.map(|p| format!("{p}% of the 5-hour limit used")),
        ];
        tray.set_tooltip(Some(parts.into_iter().flatten().collect::<Vec<_>>().join(" · ")))?;
        shown = (working, used, style);
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn the_bar_fills_from_the_bottom_beside_the_icon() {
        let icon = Image::new_owned(vec![7; 44 * 44 * 4], 44, 44);
        let solid = |percent| {
            let image = with_bar(&icon, percent);
            assert_eq!((image.width(), image.height()), (59, 44));
            assert_eq!(image.rgba()[..44 * 4], [7; 44 * 4]); // the icon itself is untouched
            // Down the middle of the bar
            let column: Vec<u8> = (0..44).map(|y| image.rgba()[((y * 59 + 53) * 4 + 3) as usize]).collect();
            assert!(column[..4].iter().chain(&column[40..]).all(|a| *a == 0));
            let count = column.iter().filter(|a| **a == 255).count();
            assert!(column[40 - count..40].iter().all(|a| *a == 255));
            count
        };
        assert_eq!([0, 50, 100, 130].map(solid), [0, 18, 36, 36]);
    }

    #[test]
    fn styles_survive_saving_and_unknown_ones_become_a_percentage() {
        for style in [LimitStyle::Percent, LimitStyle::Bar, LimitStyle::None] {
            assert_eq!(LimitStyle::from_name(style.name()), style);
            assert_eq!(serde_json::to_value(style).unwrap(), style.name());
        }
        assert_eq!(LimitStyle::from_name("?"), LimitStyle::Percent);
    }
}
