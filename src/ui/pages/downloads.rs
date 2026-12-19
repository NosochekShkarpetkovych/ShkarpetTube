use crate::downloads::{Downloads, JobStatus};
use crate::i18n::{t, tf};
use crate::store;
use crate::ui::app::{Route, navigate};
use crate::ui::widgets::*;
use crate::ui::*;
use std::sync::Arc;

const DOWNLOAD_ROW_HEIGHT: f32 = 126.0;

#[derive(Clone, PartialEq)]
enum DownloadRowStatus {
    Queued,
    Running(String),
    Done(String),
    Failed(String),
    Cancelled,
}

#[derive(Clone, PartialEq)]
struct DownloadRow {
    id: u64,
    video_id: String,
    thumbnail: String,
    title: String,
    channel_name: String,
    format: String,
    status: DownloadRowStatus,
    progress: f32,
}

impl DownloadRow {
    fn is_running(&self) -> bool {
        matches!(self.status, DownloadRowStatus::Running(_) | DownloadRowStatus::Queued)
    }
}

pub struct DownloadsPage {
    scroll: ListState,
    /// UI-sized snapshots omit the worker's cancellation token and other Job fields.
    rows: Arc<Vec<DownloadRow>>,
}

impl DownloadsPage {
    pub fn new(_window: &mut Window, _cx: &mut Context<Self>) -> Self {
        Self {
            scroll: ListState::new(0, ListAlignment::Top, px(DOWNLOAD_ROW_HEIGHT)),
            rows: Arc::default(),
        }
    }

    fn sync_rows(&mut self, rows: Vec<DownloadRow>) {
        if self.rows.as_ref() == &rows {
            return;
        }
        let old_count = self.scroll.item_count();
        let new_count = rows.len();
        let shared = old_count.min(new_count);
        if old_count != new_count {
            self.scroll.splice(shared..old_count, new_count - shared);
        }
        // Every row has a fixed slot height, so progress/status changes need no remeasure.
        self.rows = Arc::new(rows);
    }
}

fn render_download_row(row: &DownloadRow, radius: Pixels, cx: &mut App) -> AnyElement {
    let p = pal(cx);
    let (status, color): (String, Hsla) = match &row.status {
        DownloadRowStatus::Queued => (t("Queued").into(), p.text2),
        DownloadRowStatus::Running(detail) => (
            if detail.is_empty() { t("Starting…").into() } else { detail.clone() },
            p.text2,
        ),
        DownloadRowStatus::Done(path) => (tf!("Saved to {0}", path), rgb(0x2ba640).into()),
        DownloadRowStatus::Failed(error) => (tf!("Failed: {0}", error), rgb(0xff4e45).into()),
        DownloadRowStatus::Cancelled => (t("Cancelled").into(), p.text3),
    };
    let done_path = match &row.status {
        DownloadRowStatus::Done(path) => Some(path.clone()),
        _ => None,
    };
    let id = row.id;
    let video_id = row.video_id.clone();

    let card = div()
        .flex()
        .items_center()
        .gap_4()
        .p_3()
        .rounded_xl()
        .bg(p.surface)
        .child(
            div()
                .id(SharedString::from(format!("dlt-{id}")))
                .flex_none()
                .w(px(160.))
                .h(px(90.))
                .overflow_hidden()
                .cursor_pointer()
                .on_click(move |_, window, cx| {
                    navigate(Route::Watch { id: video_id.clone(), playlist: None, start: None }, window, cx)
                })
                .child(img(SharedString::from(row.thumbnail.clone())).size_full().aspect_ratio(16. / 9.).rounded(radius).object_fit(ObjectFit::Cover)),
        )
        .child(
            div()
                .flex()
                .flex_col()
                .flex_1()
                .min_w_0()
                .gap_2()
                .child(selectable_text(SharedString::from(format!("dl-title-{id}")), row.title.clone()).text_base().font_weight(FontWeight::SEMIBOLD).text_color(p.text).truncate())
                .child(selectable_text(SharedString::from(format!("dl-meta-{id}")), tf!("{0}, format {1}", row.channel_name, row.format)).text_xs().text_color(p.text2))
                .when(row.is_running(), |d| {
                    d.child(div().w_full().h(px(4.)).rounded_full().bg(p.hover).child(div().h_full().rounded_full().w(relative(row.progress.clamp(0.0, 1.0))).bg(p.accent)))
                })
                .child(selectable_text(SharedString::from(format!("dl-status-{id}")), status).text_xs().text_color(color).truncate()),
        )
        .when(row.is_running(), |d| {
            d.child(pill(SharedString::from(format!("dlc-{id}")), Some("x"), "Cancel", cx)
                .on_click(move |_, _, cx| crate::downloads::cancel(id, cx)))
        })
        .when_some(done_path, |d, path| {
            let folder_path = path.clone();
            d.child(pill(SharedString::from(format!("dlo-{id}")), Some("play"), "Open", cx)
                .on_click(move |_, _, cx| crate::downloads::open_file(&path, cx)))
                .child(icon_button(SharedString::from(format!("dlf-{id}")), "folder-open", cx)
                    .on_click(move |_, _, cx| crate::ui::app::reveal_in_folder(&folder_path, cx)))
                .child(icon_button(SharedString::from(format!("dld-{id}")), "trash-2", cx)
                    .on_click(move |_, _, cx| crate::downloads::delete_file(id, cx)))
        })
        .when(!row.is_running(), |d| {
            d.child(icon_button(SharedString::from(format!("dlr-{id}")), "x", cx)
                .on_click(move |_, _, cx| crate::downloads::remove(id, cx)))
        });

    div()
        .w_full()
        .h(px(DOWNLOAD_ROW_HEIGHT))
        .flex()
        .justify_center()
        .items_center()
        .child(div().w(px(900.)).child(card))
        .into_any_element()
}

impl Render for DownloadsPage {
    fn render(&mut self, window: &mut Window, cx: &mut Context<Self>) -> impl IntoElement {
        let p = pal(cx);
        // Snapshot only fields used by the UI; cloning Job also cloned its cancellation
        // Arc and complete compact model for every row on every progress tick.
        let rows = cx.try_global::<Downloads>().map(|d| {
            d.jobs.lock().iter().rev().map(|job| DownloadRow {
                id: job.id,
                video_id: job.video.id.clone(),
                thumbnail: job.video.thumbnail.clone(),
                title: job.video.title.clone(),
                channel_name: job.video.channel_name.clone(),
                format: job.format.clone(),
                status: match &job.status {
                    JobStatus::Queued => DownloadRowStatus::Queued,
                    JobStatus::Running => DownloadRowStatus::Running(job.detail.clone()),
                    JobStatus::Done(path) => DownloadRowStatus::Done(path.clone()),
                    JobStatus::Failed(error) => DownloadRowStatus::Failed(error.clone()),
                    JobStatus::Cancelled => DownloadRowStatus::Cancelled,
                },
                progress: job.progress,
            }).collect::<Vec<_>>()
        }).unwrap_or_default();
        self.sync_rows(rows);

        let dir = store::settings_snapshot().download_dir.clone();
        let ytdlp = crate::api::streams::ytdlp_path().is_some();
        let radius = rems(0.5 * thumbnail_corner_scale());
        let dir2 = dir.clone();
        let has_completed = self.rows.iter().any(|row| !row.is_running());

        let header = div()
            .w(px(900.))
            .flex()
            .flex_col()
            .gap_4()
            .child(
                div()
                    .flex()
                    .items_center()
                    .justify_between()
                    .child(section_title(t("Downloads"), cx).text_3xl())
                    .child(
                        div()
                            .flex()
                            .gap_2()
                            .when(has_completed, |d| {
                                d.child(pill("dl-clear", Some("list-x"), "Clear list", cx)
                                    .on_click(|_, _, cx| crate::downloads::clear_history(cx)))
                            })
                            .child(pill("dl-change", Some("folder-cog"), "Change folder", cx).on_click(|_, _, cx| {
                                let rx = cx.prompt_for_paths(PathPromptOptions {
                                    files: false,
                                    directories: true,
                                    multiple: false,
                                    prompt: Some(t("Save downloads here").into()),
                                });
                                cx.spawn(async move |cx| {
                                    if let Ok(Ok(Some(paths))) = rx.await {
                                        if let Some(d) = paths.into_iter().next() {
                                            store::update_settings(|s| {
                                                s.download_dir = d.to_string_lossy().into_owned();
                                                s.download_dir_chosen = true;
                                            });
                                            let _ = cx.update(|cx| cx.refresh_windows());
                                        }
                                    }
                                }).detach();
                            }))
                            .child(pill("dl-folder", Some("folder-open"), "Open folder", cx).on_click(move |_, _, _| {
                                let _ = std::fs::create_dir_all(&dir2);
                                let _ = open::that(&dir2);
                            })),
                    ),
            )
            .child(selectable_text(
                "dl-dir-info",
                tf!("Saving to {0}. Engine {1}", dir, if ytdlp {
                    t("yt-dlp (all qualities, SponsorBlock chapters)")
                } else {
                    t("built-in (combined 360p/720p or audio only). Install yt-dlp for more")
                }),
            ).text_sm().text_color(p.text2));

        let rows = self.rows.clone();
        let body = if rows.is_empty() {
            div().absolute().inset_0().px_6().pt_6()
                .child(empty_state("download", "No downloads yet", "", cx))
                .into_any_element()
        } else {
            list(self.scroll.clone(), move |index, _, cx| render_download_row(&rows[index], radius, cx))
                .absolute()
                .inset_0()
                .px_6()
                .pt_2()
                .pb_24()
                .into_any_element()
        };

        div().size_full().flex().flex_col()
            .child(div().flex_none().flex().justify_center().px_6().pt_6().child(header))
            .child(div().relative().min_h_0().flex_1().child(scroll_viewport("dl-scroll", &self.scroll, body, window, cx)))
    }
}
