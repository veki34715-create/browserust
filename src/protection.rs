use super::*;
use panels::{hint, primary, section};

impl Browser {
    pub(super) fn apply_rules(&mut self, ctx: &Context) {
        self.blocker.configure(&self.data.protection);
        if !self.data.disable_scripts {
            for tab in &mut self.tabs {
                if let Some(view) = &tab.view {
                    #[cfg(windows)]
                    if let Err(message) = blocker::early_filter(
                        view,
                        &mut tab.early_filter,
                        !self.data.protection.disabled
                            && self.data.protection.exceptions.is_empty(),
                    ) {
                        self.notice = message;
                    }
                    blocker::cosmetic(
                        view,
                        &tab.url,
                        self.data.protection.enabled_for(&tab.url),
                        true,
                    )
                }
            }
        }
        self.dirty = true;
        ctx.request_repaint();
    }

    pub fn protection_panel(&mut self, ui: &mut Ui) {
        let t = self.theme();
        let mut on = !self.data.protection.disabled;
        if toggle(ui, t, "Block ads and trackers", &mut on) {
            self.data.protection.disabled = !on;
            self.apply_rules(ui.ctx());
        }
        hint(
            ui,
            "Protects all sites by default. EasyList and AdAway filters run on this device to block ad requests, pop-ups and page ads.",
        );
        #[cfg(not(windows))]
        if self.blocker.basic_only() {
            hint(
                ui,
                "WebKit rejected the full list. Using built-in network rules and EasyList page filters.",
            );
        }
        if let Some(message) = self.blocker.error() {
            ui.colored_label(ui.visuals().error_fg_color, message);
            if ui.button("Retry filters").clicked() {
                self.apply_rules(ui.ctx());
            }
        } else if !self.blocker.ready() {
            hint(ui, "Applying rules…");
        }
        let tab = &self.tabs[self.active];
        let loaded = tab.view.is_some();
        if let Some(site) = blocker::domain(&tab.url) {
            ui.separator();
            section(ui, "This site");
            ui.label(RichText::new(&site).font(bold(14.)));
            if tab.private {
                hint(ui, "Use a regular tab to save a site exception.");
            } else if on {
                let mut enabled = !self.data.protection.exceptions.contains(&site);
                if toggle(ui, t, "Protect this site", &mut enabled) {
                    if enabled {
                        self.data.protection.exceptions.retain(|s| s != &site);
                    } else {
                        self.data.protection.exceptions.push(site);
                    }
                    self.apply_rules(ui.ctx());
                }
            }
        }
        if loaded {
            hint(
                ui,
                "New rules affect future requests. Reload to apply them to the whole page.",
            );
            if self.blocker.ready() && self.row(ui, "rotate-cw", "Reload page", "Ctrl+R") {
                self.command(ui.ctx(), "R", false);
                self.panel(Panel::Web);
                return;
            }
        }
        ui.separator();
        section(ui, "Custom rules");
        hint(
            ui,
            "Block a domain and its subdomains, or allow ads on one exact site. Only the host name is saved.",
        );
        let h = ui.add(
            TextEdit::singleline(&mut self.rules_input)
                .id(Id::new("ad-domain-input"))
                .hint_text("ads.example.com")
                .char_limit(2048)
                .desired_width(f32::INFINITY)
                .margin(Margin::symmetric(10, 8)),
        );
        let enter = h.lost_focus() && ui.input(|i| i.key_pressed(Key::Enter));
        let (block, allow) = ui
            .horizontal(|ui| {
                (
                    primary(ui, "Block domain", t.accent),
                    ui.button("Allow on site").clicked(),
                )
            })
            .inner;
        if block || allow || enter {
            if let Some(domain) = blocker::domain(&self.rules_input) {
                let list = if allow {
                    &mut self.data.protection.exceptions
                } else {
                    &mut self.data.protection.custom
                };
                if !list.contains(&domain) {
                    list.insert(0, domain);
                    self.apply_rules(ui.ctx());
                }
                self.rules_input.clear();
            } else {
                self.flash("Enter a domain or a web address");
            }
        }
        for exceptions in [false, true] {
            let list = if exceptions {
                &self.data.protection.exceptions
            } else {
                &self.data.protection.custom
            };
            if list.is_empty() {
                continue;
            }
            section(
                ui,
                if exceptions {
                    "Allowed sites"
                } else {
                    "Blocked domains"
                },
            );
            for (index, domain) in list.iter().enumerate() {
                if self.row(
                    ui,
                    if exceptions { "shield-off" } else { "ban" },
                    domain,
                    "Remove",
                ) {
                    if exceptions {
                        self.data.protection.exceptions.remove(index);
                    } else {
                        self.data.protection.custom.remove(index);
                    }
                    self.apply_rules(ui.ctx());
                    return;
                }
            }
        }
        ui.separator();
        hint(
            ui,
            "YouTube filtering removes known ad placements and clicks available Skip buttons. Some video ads may still play. Allow a site if filtering breaks it.",
        );
    }
}
