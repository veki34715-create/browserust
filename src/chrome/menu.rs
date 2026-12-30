//! Page context menus use native WebView2 commands. Only the ID comes back
//! to the host. A fresh profile lookup decides which document can be opened.
use super::*;
use std::{cell::RefCell, rc::Rc};
use webview2_com::{ContextMenuRequestedEventHandler, CustomItemSelectedEventHandler};
use windows::core::Result as WinResult;

pub(super) const EDITOR: &str = "iphcomljdfghbkdcfndaijbokpgddeno";
type Choices = Rc<RefCell<Vec<(String, String)>>>;

#[derive(Default)]
pub(super) struct Menu {
    choices: Choices,
    initialized: bool,
    pub(super) pending: Option<(u64, String)>,
}

impl Manager {
    pub(super) fn update_menu(&mut self) {
        let mut choices = Vec::new();
        for ((name, item), entry) in self.items.iter().zip(&self.entries) {
            let mut active = windows::core::BOOL::default();
            if !entry.pages.is_empty()
                && unsafe { item.IsEnabled(&mut active) }.is_ok()
                && active.as_bool()
                && let Some(id) = surface::identity(item)
            {
                let name: String = name
                    .chars()
                    .filter(|ch| !ch.is_control())
                    .take(70)
                    .collect();
                choices.push((id, name.replace('&', "&&")));
            }
        }
        choices.sort_by(|a, b| a.1.cmp(&b.1));
        *self.menu.choices.borrow_mut() = choices;
        self.menu.initialized = true;
    }
    pub(super) fn resolve_menu(&mut self, tab: &Tab, open: bool) {
        let Some((generation, id)) = self.menu.pending.take() else {
            return;
        };
        if !open || generation != tab.generation || tab.private || tab.view.is_none() {
            return;
        }
        let result = self
            .items
            .iter()
            .position(|(_, item)| surface::identity(item).as_ref() == Some(&id))
            .ok_or("This extension is no longer installed.")
            .and_then(|i| self.launch(i, 0, tab.id));
        if let Err(message) = result {
            self.note = message.into();
        }
    }
    pub fn request_page(&mut self, generation: u64, id: String) {
        self.close_surface();
        self.menu.pending = Some((generation, id));
        self.refresh_list();
    }
    pub fn attach_menu(
        &mut self,
        view: &WebView,
        send: impl Fn(Event) + 'static,
        check: bool,
    ) -> WinResult<()> {
        let web = view.webview().cast::<ICoreWebView2_11>()?;
        let env = view.environment().cast::<ICoreWebView2Environment9>()?;
        let choices = self.menu.choices.clone();
        let send: Rc<dyn Fn(Event)> = Rc::new(send);
        let handler = ContextMenuRequestedEventHandler::create(Box::new(move |_, args| {
            let Some(args) = args else { return Ok(()) };
            let choices = choices.borrow().clone();
            if choices.is_empty() {
                return Ok(());
            }
            unsafe {
                let items = args.MenuItems()?;
                let mut count = 0;
                items.Count(&mut count)?;
                let mut original = None;
                for i in 0..count {
                    let item = items.GetValueAtIndex(i)?;
                    let mut text = PWSTR::null();
                    if item.Label(&mut text).is_ok()
                        && !text.is_null()
                        && editor_label(&take_pwstr(text))
                    {
                        original = Some((i, item));
                        break;
                    }
                }
                let make = |id: String,
                            label: &str,
                            icon: Option<windows::Win32::System::Com::IStream>|
                 -> WinResult<_> {
                    let item = env.CreateContextMenuItem(
                        &HSTRING::from(label),
                        icon.as_ref(),
                        COREWEBVIEW2_CONTEXT_MENU_ITEM_KIND_COMMAND,
                    )?;
                    let send = send.clone();
                    let callback = CustomItemSelectedEventHandler::create(Box::new(move |_, _| {
                        send(Event::ExtensionPage(id.clone()));
                        Ok(())
                    }));
                    let mut token = 0;
                    item.add_CustomItemSelected(&callback, &mut token)?;
                    Ok(item)
                };
                if choices.iter().any(|(id, _)| id == EDITOR) {
                    let pos = original.as_ref().map_or(count, |(i, _)| *i);
                    let icon = original.as_ref().and_then(|(_, item)| item.Icon().ok());
                    let command = make(EDITOR.into(), "Edit Cookies", icon)
                        .or_else(|_| make(EDITOR.into(), "Edit Cookies", None))?;
                    items.InsertValueAtIndex(pos, &command)?;
                    if original.is_some() {
                        items.RemoveValueAtIndex(pos + 1)?;
                    } else {
                        count += 1;
                    }
                    if check {
                        println!(
                            "Native Edit Cookies command inserted (replaced existing item: {}).",
                            original.is_some()
                        );
                        return select_test_command(&args, &items.GetValueAtIndex(pos)?);
                    }
                }
                let other: Vec<_> = choices.into_iter().filter(|(id, _)| id != EDITOR).collect();
                if !other.is_empty() {
                    let submenu = env.CreateContextMenuItem(
                        &HSTRING::from("Extensions"),
                        None,
                        COREWEBVIEW2_CONTEXT_MENU_ITEM_KIND_SUBMENU,
                    )?;
                    let children = submenu.Children()?;
                    let mut selected = None;
                    for (i, (id, name)) in other.into_iter().enumerate() {
                        let command = make(id, &name, None)?;
                        children.InsertValueAtIndex(i as u32, &command)?;
                        if check && name == "Browserust popup check" {
                            println!("Native extension submenu command inserted.");
                            selected = Some(command);
                        }
                    }
                    items.InsertValueAtIndex(count, &submenu)?;
                    if let Some(item) = selected {
                        return select_test_command(&args, &item);
                    }
                }
            }
            Ok(())
        }));
        let mut token = 0;
        unsafe {
            web.add_ContextMenuRequested(&handler, &mut token)?;
        }
        if !self.menu.initialized && self.busy.is_none() && self.action.is_none() {
            self.action = Some(Action::List);
        }
        Ok(())
    }
}
// Smoke checks ask WebView2 to dispatch the command by its real menu ID.
fn select_test_command(
    args: &ICoreWebView2ContextMenuRequestedEventArgs,
    item: &ICoreWebView2ContextMenuItem,
) -> WinResult<()> {
    unsafe {
        let mut id = 0;
        item.CommandId(&mut id)?;
        args.SetHandled(true)?;
        args.SetSelectedCommandId(id)
    }
}
fn editor_label(label: &str) -> bool {
    label
        .replace('&', "")
        .trim()
        .eq_ignore_ascii_case("Edit Cookies")
}

#[cfg(test)]
mod tests {
    #[test]
    fn recognize_only_editor_command() {
        assert!(super::editor_label("&Edit Cookies"));
        assert!(!super::editor_label("Edit Cookies settings"));
        assert!(!super::editor_label("Delete cookies"));
    }
}
