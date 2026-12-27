//! The dialog that asks whether to open a pack a `lata://` link brought: its name, the site
//! it came from, the game version and how many mods it has, with a warning when some of them
//! came inside the pack. A link never makes an instance on its own; this is where the user
//! decides.

use gpui_kit::assets::IconName;
use gpui_kit::component::dialog::DialogEntrance;
use gpui_kit::component::{ActiveTheme, Icon, WindowExt};
use gpui_kit::prelude::FluentBuilder as _;
use gpui_kit::*;

use super::fetch::Fetched;
use crate::instance::build;
use crate::instance::mod_add::{SUMMARY, picture};
use crate::shell::Shell;
use crate::ui::{self, FancyButton, Meta};

const WIDTH: f32 = 580.;

pub fn open(found: Fetched, shell: WeakEntity<Shell>, window: &mut Window, cx: &mut App) {
    let handle = window.window_handle();
    let view = cx.new(|_| OpenPack {
        found,
        shell: shell.clone(),
        kept: false,
    });
    // However the dialog closes, a pack turned down leaves no file behind and the next link
    // that was waiting gets its turn.
    cx.observe_release(&view, move |view, cx| {
        if !view.kept {
            view.found.discard();
        }
        let _ = shell.update(cx, |shell, cx| shell.link_closed(handle, cx));
    })
    .detach();
    window.open_dialog(cx, move |dialog, _, _| {
        dialog
            .entrance(DialogEntrance::FadeSlide)
            .title(t!("Open pack"))
            .centered()
            .w(px(WIDTH))
            .child(view.clone())
    });
}

struct OpenPack {
    found: Fetched,
    shell: WeakEntity<Shell>,
    /// Whether the pack was accepted: its file then goes once the instance is made.
    kept: bool,
}

impl OpenPack {
    fn accept(&mut self, window: &mut Window, cx: &mut Context<Self>) {
        self.kept = true;
        let (shell, path) = (self.shell.clone(), self.found.path.clone());
        let from = Some(self.found.url.clone());
        window.close_dialog(cx);
        // After this update ends, so the instance's page opens once this dialog is closing.
        window.defer(cx, move |window, cx| {
            Shell::import_pack(shell, path, from, window, cx)
        });
    }

    /// The game version the pack brings: the one it was made on when it keeps it, else its
    /// channel, whose newest version comes.
    fn version(&self) -> String {
        let made_on = &self.found.index.build;
        made_on
            .id
            .filter(|_| !made_on.depots.is_empty())
            .and_then(|id| build::version(id, None))
            .unwrap_or_else(|| crate::i18n::tr(&build::channel(&made_on.branch)).to_owned())
    }
}

impl Render for OpenPack {
    fn render(&mut self, _: &mut Window, cx: &mut Context<Self>) -> impl IntoElement {
        let theme = cx.theme();
        let index = &self.found.index;
        let name = match index.name.trim() {
            "" => t!("Shared pack").to_owned(),
            name => name.to_owned(),
        };
        let summary = index.summary.trim().to_owned();
        let mods = tn!(
            index.workshop.len() + self.found.loose,
            "{n} mod",
            "{n} mods"
        );
        let loose = self.found.loose;
        div()
            .flex()
            .flex_col()
            .gap_6()
            .pt_2()
            .child(ui::enter(
                div()
                    .flex()
                    .items_start()
                    .gap_4()
                    .child(picture(None, IconName::Box, SUMMARY, px(8.), cx))
                    .child(
                        div()
                            .flex()
                            .flex_col()
                            .flex_1()
                            .min_w_0()
                            .gap_1p5()
                            .child(
                                div()
                                    .text_base()
                                    .font_weight(FontWeight::SEMIBOLD)
                                    .line_clamp(2)
                                    .text_ellipsis()
                                    .child(name),
                            )
                            .when(!summary.is_empty(), |this| {
                                this.child(
                                    div()
                                        .text_sm()
                                        .text_color(theme.muted_foreground)
                                        .line_clamp(3)
                                        .text_ellipsis()
                                        .child(summary),
                                )
                            })
                            .child(
                                div()
                                    .flex()
                                    .flex_wrap()
                                    .gap_x_4()
                                    .gap_y_1()
                                    .child(Meta::new(IconName::Globe, self.found.host.clone()))
                                    .child(Meta::new(IconName::Gamepad, self.version()))
                                    .child(Meta::new(IconName::Puzzle, mods)),
                            ),
                    ),
                "link-pack",
            ))
            .when(loose > 0, |this| {
                this.child(
                    div()
                        .flex()
                        .items_start()
                        .gap_2()
                        .text_sm()
                        .text_color(ui::warning_text(cx))
                        .child(Icon::new(IconName::TriangleAlert).size_4().flex_none())
                        // Its own box, so the line wraps instead of running out of the dialog.
                        .child(div().flex_1().min_w_0().child(tn!(
                            loose,
                            "Heads up! {n} mod comes inside this pack, not from the Workshop. Open it only if you trust who shared it.",
                            "Heads up! {n} mods come inside this pack, not from the Workshop. Open it only if you trust who shared it."
                        ))),
                )
            })
            .child(
                div()
                    .flex()
                    .justify_end()
                    .gap_2()
                    .child(
                        ui::secondary("pack-cancel", t!("Cancel"))
                            .on_click(|_, window, cx| window.close_dialog(cx)),
                    )
                    .child(
                        FancyButton::new("pack-open", t!("Make instance"))
                            .small()
                            .icon(IconName::Plus)
                            .on_click(cx.listener(|this, _, window, cx| this.accept(window, cx))),
                    ),
            )
    }
}
