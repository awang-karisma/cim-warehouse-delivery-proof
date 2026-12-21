use std::path::PathBuf;

use gpui::PathPromptOptions;
use gpui_kit::component::button::{Button, ButtonVariants};
use gpui_kit::component::group_box::GroupBox;
use gpui_kit::component::label::Label;
use gpui_kit::component::{ActiveTheme, Disableable, Sizable, h_flex, v_flex};
use gpui_kit::prelude::FluentBuilder;
use gpui_kit::*;
use warehouse_delivery_proof::photo_organizer::{
    IntakeReview, PhotoWarning, scan_intake, validate_folders,
};
use warehouse_delivery_proof::settings::{PhotoIntakeSettings, Settings, settings_path};

use crate::i18n::Message;
use crate::shell::Translate;

const PHOTO_ROW_HEIGHT: f32 = 32.;

#[derive(Clone, Copy)]
struct Folder {
    label: &'static str,
    field: fn(&mut PhotoIntakeSettings) -> &mut Option<PathBuf>,
}

impl Folder {
    const ALL: [Self; 3] = [
        Self {
            label: "intake-folder",
            field: |folders| &mut folders.intake_folder,
        },
        Self {
            label: "intake-duplicates-folder",
            field: |folders| &mut folders.duplicates_folder,
        },
        Self {
            label: "intake-holding-folder",
            field: |folders| &mut folders.holding_folder,
        },
    ];
}

pub(crate) struct PhotoOrganizerView {
    folders: Option<PhotoIntakeSettings>,
    picking: bool,
    scanning: bool,
    folder_error: Option<Message>,
    review: Option<Result<IntakeReview, Message>>,
}

impl PhotoOrganizerView {
    pub fn new() -> Self {
        let (folders, folder_error) = match Settings::load(&settings_path()) {
            Ok(settings) => (Some(settings.photo_intake), None),
            Err(error) => (None, Some(Message::from(error.notice()))),
        };
        Self {
            folders,
            picking: false,
            scanning: false,
            folder_error,
            review: None,
        }
    }

    fn pick_folder(&mut self, folder: Folder, cx: &mut Context<Self>) {
        self.picking = true;
        self.folder_error = None;
        cx.notify();
        let receiver = cx.prompt_for_paths(PathPromptOptions {
            files: false,
            directories: true,
            multiple: false,
            prompt: Some(cx.t(folder.label)),
        });
        cx.spawn(async move |this, cx| {
            let selection = receiver.await;
            this.update(cx, |view, cx| {
                view.picking = false;
                match selection {
                    Ok(Ok(Some(paths))) => {
                        if let Some(path) = paths.into_iter().next() {
                            view.save_folder(folder, Some(path));
                        }
                    }
                    Ok(Err(error)) => {
                        view.folder_error = Some(
                            Message::new("intake-picker-error").arg("detail", error.to_string()),
                        );
                    }
                    _ => {}
                }
                cx.notify();
            })
            .ok();
        })
        .detach();
    }

    fn save_folder(&mut self, folder: Folder, selection: Option<PathBuf>) {
        let path = settings_path();
        let result = (|| {
            let mut settings =
                Settings::load(&path).map_err(|error| Message::from(error.notice()))?;
            *(folder.field)(&mut settings.photo_intake) = selection;
            validate_folders(&settings).map_err(|notice| Message::from(&notice))?;
            settings
                .save(&path)
                .map_err(|detail| Message::new("intake-save-error").arg("detail", detail))?;
            Ok(settings.photo_intake)
        })();
        match result {
            Ok(folders) => {
                self.folders = Some(folders);
                self.review = None;
                self.folder_error = None;
            }
            Err(error) => self.folder_error = Some(error),
        }
    }

    fn adjust_gap(&mut self, increase: bool) {
        let path = settings_path();
        let result = (|| {
            let mut settings =
                Settings::load(&path).map_err(|error| Message::from(error.notice()))?;
            let gap = &mut settings.photo_intake.rolling_gap_minutes;
            *gap = if increase {
                gap.saturating_add(5)
            } else {
                gap.saturating_sub(5)
            };
            settings
                .save(&path)
                .map_err(|detail| Message::new("intake-save-error").arg("detail", detail))?;
            Ok(settings.photo_intake)
        })();
        match result {
            Ok(folders) => {
                self.folders = Some(folders);
                self.review = None;
                self.folder_error = None;
            }
            Err(error) => self.folder_error = Some(error),
        }
    }

    fn scan(&mut self, cx: &mut Context<Self>) {
        self.scanning = true;
        self.review = None;
        cx.notify();
        cx.spawn(async move |this, cx| {
            let review = cx
                .background_executor()
                .spawn(async {
                    let settings = Settings::load(&settings_path())
                        .map_err(|error| Message::from(error.notice()))?;
                    scan_intake(&settings).map_err(|notice| Message::from(&notice))
                })
                .await;
            this.update(cx, |view, cx| {
                view.scanning = false;
                view.review = review.transpose();
                cx.notify();
            })
            .ok();
        })
        .detach();
    }

    fn review_section(&self, cx: &mut Context<Self>) -> impl IntoElement {
        let count = match &self.review {
            Some(Ok(review)) => review.photos.len(),
            _ => 0,
        };
        let status = if self.scanning {
            Some(cx.t("intake-scanning"))
        } else {
            match &self.review {
                Some(Ok(_)) if count == 0 => Some(cx.t("intake-review-empty")),
                Some(Ok(_)) => {
                    Some(cx.message(&Message::new("intake-review-count").arg("count", count)))
                }
                Some(Err(error)) => Some(cx.message(error)),
                None => None,
            }
        };
        v_flex()
            .gap_2()
            .child(Label::new(cx.t("intake-review-heading")))
            .child(
                Button::new("intake-scan")
                    .label(cx.t("intake-scan"))
                    .disabled(
                        self.scanning
                            || self.picking
                            || !self
                                .folders
                                .as_ref()
                                .is_some_and(|f| f.intake_folder.is_some()),
                    )
                    .on_click(cx.listener(|view, _, _, cx| view.scan(cx))),
            )
            .children(status.map(Label::new))
            .when(count > 0, |list| {
                let Some(Ok(review)) = &self.review else {
                    return list;
                };
                let rows = review
                    .groups
                    .iter()
                    .map(|group| {
                        1 + group
                            .photos
                            .iter()
                            .map(|p| {
                                1 + usize::from(p.timestamp.is_some())
                                    + p.warnings.len()
                                    + usize::from(p.gps.is_some())
                            })
                            .sum::<usize>()
                    })
                    .sum::<usize>();
                list.child(
                    uniform_list(
                        "intake-photos",
                        rows,
                        cx.processor(|view, range: std::ops::Range<usize>, _, cx| {
                            let Some(Ok(review)) = &view.review else {
                                return Vec::new();
                            };
                            let mut items = Vec::new();
                            for (index, group) in review.groups.iter().enumerate() {
                                let date = group.date.map_or_else(
                                    || cx.t("intake-unknown-date").to_string(),
                                    |d| d.to_string(),
                                );
                                let heading = cx.message(
                                    &Message::new("intake-group-heading")
                                        .arg("number", index + 1)
                                        .arg("date", date),
                                );
                                items.push((heading.to_string(), None));
                                for photo in &group.photos {
                                    let path = photo.path.to_string_lossy().into_owned();
                                    items.push((path.clone(), Some(path)));
                                    if let Some(timestamp) = photo.timestamp {
                                        items.push((
                                            cx.message(
                                                &Message::new("intake-candidate-time")
                                                    .arg("time", timestamp.to_string()),
                                            )
                                            .to_string(),
                                            None,
                                        ));
                                    }
                                    for warning in &photo.warnings {
                                        let key = match warning {
                                            PhotoWarning::MissingDate => {
                                                "intake-warning-missing-date"
                                            }
                                            PhotoWarning::MissingTime => {
                                                "intake-warning-missing-time"
                                            }
                                            PhotoWarning::MetadataConflict => {
                                                "intake-warning-conflict"
                                            }
                                        };
                                        let text = if *warning == PhotoWarning::MetadataConflict {
                                            format!(
                                                "{}: {}",
                                                cx.t(key),
                                                photo
                                                    .exif_timestamp
                                                    .map(|t| t.to_string())
                                                    .unwrap_or_default()
                                            )
                                        } else {
                                            cx.t(key).to_string()
                                        };
                                        items.push((text, None));
                                    }
                                    if let Some(gps) = &photo.gps {
                                        items.push((
                                            format!("{}: {gps}", cx.t("intake-gps-evidence")),
                                            None,
                                        ));
                                    }
                                }
                            }
                            let copy = cx.t("intake-copy-path");
                            range
                                .map(|index| {
                                    let (text, path) = &items[index];
                                    h_flex()
                                        .id(index)
                                        .w_full()
                                        .h(px(PHOTO_ROW_HEIGHT))
                                        .px_2()
                                        .gap_2()
                                        .child(
                                            div()
                                                .flex_1()
                                                .min_w_0()
                                                .overflow_hidden()
                                                .whitespace_nowrap()
                                                .text_ellipsis_middle()
                                                .child(SharedString::from(text.clone())),
                                        )
                                        .children(path.as_ref().map(|path| {
                                            let path = path.clone();
                                            Button::new("intake-copy-path")
                                                .label(copy.clone())
                                                .ghost()
                                                .small()
                                                .on_click(move |_, _, cx| {
                                                    cx.write_to_clipboard(
                                                        ClipboardItem::new_string(path.clone()),
                                                    );
                                                })
                                        }))
                                })
                                .collect()
                        }),
                    )
                    .h(px(PHOTO_ROW_HEIGHT * rows.min(8) as f32))
                    .border_1()
                    .border_color(cx.theme().border),
                )
            })
    }
}

impl Render for PhotoOrganizerView {
    fn render(&mut self, _: &mut Window, cx: &mut Context<Self>) -> impl IntoElement {
        let busy = self.scanning || self.picking;
        let mut folders = v_flex()
            .gap_2()
            .child(Label::new(cx.t("intake-settings-heading")));
        if let Some(config) = &mut self.folders {
            for folder in Folder::ALL {
                let path = (folder.field)(config).as_deref();
                let key = folder.label;
                folders = folders.child(
                    v_flex()
                        .gap_1()
                        .child(Label::new(cx.t(key)))
                        .child(Label::new(path.map_or_else(
                            || cx.t("intake-folder-unset"),
                            |path| path.to_string_lossy().into_owned().into(),
                        )))
                        .child(
                            h_flex()
                                .gap_2()
                                .child(
                                    Button::new(SharedString::from(format!("{key}-choose")))
                                        .label(cx.t("intake-folder-choose"))
                                        .disabled(busy)
                                        .on_click(cx.listener(move |view, _, _, cx| {
                                            view.pick_folder(folder, cx);
                                        })),
                                )
                                .when(path.is_some(), |row| {
                                    row.child(
                                        Button::new(SharedString::from(format!("{key}-clear")))
                                            .label(cx.t("intake-folder-clear"))
                                            .disabled(busy)
                                            .on_click(cx.listener(move |view, _, _, cx| {
                                                view.save_folder(folder, None);
                                                cx.notify();
                                            })),
                                    )
                                }),
                        ),
                );
            }
            folders = folders.child(
                h_flex()
                    .gap_2()
                    .child(Label::new(cx.message(
                        &Message::new("intake-gap").arg("minutes", config.rolling_gap_minutes),
                    )))
                    .child(
                        Button::new("intake-gap-decrease")
                            .label(cx.t("intake-gap-decrease"))
                            .disabled(busy)
                            .on_click(cx.listener(|view, _, _, cx| {
                                view.adjust_gap(false);
                                cx.notify();
                            })),
                    )
                    .child(
                        Button::new("intake-gap-increase")
                            .label(cx.t("intake-gap-increase"))
                            .disabled(busy)
                            .on_click(cx.listener(|view, _, _, cx| {
                                view.adjust_gap(true);
                                cx.notify();
                            })),
                    ),
            );
        }
        GroupBox::new()
            .title(Label::new(cx.t("intake-heading")))
            .child(folders)
            .children(
                self.folder_error
                    .as_ref()
                    .map(|error| Label::new(cx.message(error)).text_color(cx.theme().danger)),
            )
            .child(self.review_section(cx))
    }
}
