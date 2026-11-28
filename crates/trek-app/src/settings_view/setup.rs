//! Settings › Get Set Up: the setup checklist (`setup::checklist`). Each item opens its
//! onboarding step alone, with Done back here; what's done or was looked at is ticked off.
//! Nothing on it is needed to start a thread.

use super::SettingsView;
use crate::scale::text;
use crate::ui;
use gpui_kit::component::button::{Button, ButtonVariants as _};
use gpui_kit::component::{ActiveTheme as _, Icon, IconName, Sizable as _, h_flex};
use gpui_kit::prelude::FluentBuilder as _;
use gpui_kit::*;

impl SettingsView {
    pub(super) fn get_set_up_page(&mut self, cx: &mut Context<Self>) -> Vec<AnyElement> {
        let items = crate::setup::checklist_here(self.workspace.read(cx));
        let done = items.iter().filter(|i| i.done).count();
        let theme = cx.theme().clone();
        let green = crate::palette::emerald(cx);
        let mut rows = vec![];
        for item in &items {
            let step = item.step;
            let ws = self.workspace.clone();
            let open = Button::new(SharedString::from(format!("setup-item-{}", step.key())))
                .small()
                .when(!item.done, |b| b.outline())
                .when(item.done, |b| b.ghost())
                .label(if item.done { "Open" } else { "Set up" })
                .on_click(move |_, _, cx| ws.update(cx, |ws, cx| ws.open_setup_step(step, cx)));
            let control = h_flex()
                .gap(px(10.))
                .when(item.done, |el| {
                    el.child(
                        h_flex()
                            .id(SharedString::from(format!("setup-done-{}", step.key())))
                            .test_support()
                            .gap(px(5.))
                            .text_size(px(text::BODY))
                            .text_color(green)
                            .child(Icon::new(IconName::Check).size(px(13.)).text_color(green))
                            .child("Done"),
                    )
                })
                .child(open);
            rows.push(Self::row(item.title, item.detail.clone(), control, cx));
        }
        let shown = !self.workspace.read(cx).settings.onboarding.card_dismissed;
        rows.push(Self::row(
            "Reminder under new threads",
            "A small card under the new-thread composer while there's setup left.",
            self.switch("setup-card-shown", shown, |s, v| {
                s.onboarding.card_dismissed = !v
            }),
            cx,
        ));
        vec![
            div()
                .id("setup-progress")
                .test_support()
                .pb(px(12.))
                .text_size(px(text::BODY))
                .text_color(theme.muted_foreground)
                .child(format!("{done} of {} done", items.len()))
                .into_any_element(),
            ui::group(rows, cx),
        ]
    }
}
