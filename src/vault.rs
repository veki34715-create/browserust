//! Manual, offline password manager. Credentials never enter the profile or a webview.
use super::*;
use crate::art::Theme;
use argon2::{Algorithm, Argon2, Block, Params, Version};
use chacha20poly1305::{KeyInit, XChaCha20Poly1305, XNonce, aead::AeadInPlace};
use panels::{hint, primary, section};
use serde::{Deserialize, Serialize};
use std::{
    fs::{File, OpenOptions},
    io::{Read, Write},
    path::Path,
};
use zeroize::{Zeroize, ZeroizeOnDrop, Zeroizing};

#[path = "vault_import.rs"]
mod import;
type Outcome<T> = Result<T, &'static str>;
type Secret = Zeroizing<String>;
type VaultKey = Zeroizing<[u8; 32]>;

const FILE: &str = "vault.br";
const MAGIC: &[u8; 8] = b"BRVAULT1";
const HEADER: usize = MAGIC.len() + 16 + 24;
const MAX_SIZE: usize = 8 * 1024 * 1024;
const IDLE: Duration = Duration::from_secs(120);
const AUTH_ERROR: &str = "Check your passphrase. The vault may also have been changed or damaged.";
const READ_ERROR: &str = "Could not read the local vault file.";
const WRITE_ERROR: &str = "Could not save your vault. Check disk space and permissions.";
const CONFLICT: &str = "Vault changed in another window. Lock and reopen it before editing.";
const TOO_BIG: &str = "Vault exceeds the 8 MiB limit.";
const ENTROPY_ERROR: &str = "Secure randomness unavailable. Try again later.";

#[derive(Default, Clone, Serialize, Deserialize, Zeroize, ZeroizeOnDrop)]
struct Login {
    site: String,
    username: String,
    password: String,
}

struct Session {
    key: VaultKey,
    salt: [u8; 16],
    logins: Vec<Login>,
    // Only ciphertext. Detect writes by another browser instance, including on disk replacement.
    snapshot: Option<Vec<u8>>,
}

fn random<const N: usize>() -> Outcome<[u8; N]> {
    let mut bytes = [0; N];
    getrandom::fill(&mut bytes).map_err(|_| ENTROPY_ERROR)?;
    Ok(bytes)
}

fn generate() -> Outcome<String> {
    const ALPHABET: &[u8; 64] = b"abcdefghijklmnopqrstuvwxyzABCDEFGHIJKLMNOPQRSTUVWXYZ0123456789-_";
    let mut bytes = Zeroizing::new([0u8; 24]);
    getrandom::fill(bytes.as_mut()).map_err(|_| ENTROPY_ERROR)?;
    Ok(bytes
        .iter()
        .map(|b| ALPHABET[(b & 63) as usize] as char)
        .collect())
}

// v1 uses the second recommended Argon2id profile from RFC 9106.
// File contents never control the KDF cost.
fn derive(passphrase: &str, salt: &[u8; 16]) -> Outcome<VaultKey> {
    let fail = "Could not derive the vault key.";
    let params = Params::new(65536, 3, 4, Some(32)).map_err(|_| fail)?;
    let mut memory = Zeroizing::new(Vec::new());
    let blocks = params.block_count();
    memory.try_reserve_exact(blocks).map_err(|_| fail)?;
    memory.resize(blocks, Block::default());
    let mut key = Zeroizing::new([0; 32]);
    Argon2::new(Algorithm::Argon2id, Version::V0x13, params)
        .hash_password_into_with_memory(
            passphrase.as_bytes(),
            salt,
            key.as_mut(),
            memory.as_mut_slice(),
        )
        .map_err(|_| fail)?;
    Ok(key)
}

fn read_file(path: &Path) -> Outcome<Vec<u8>> {
    let mut bytes = Vec::new();
    File::open(path)
        .and_then(|f| f.take(MAX_SIZE as u64 + 1).read_to_end(&mut bytes))
        .map_err(|_| READ_ERROR)?;
    if bytes.len() > MAX_SIZE {
        return Err(TOO_BIG);
    }
    Ok(bytes)
}

impl Session {
    fn open(path: &Path, passphrase: &str, create: bool) -> Outcome<Self> {
        if create {
            let salt = random()?;
            return Ok(Self {
                key: derive(passphrase, &salt)?,
                salt,
                logins: Vec::new(),
                snapshot: None,
            });
        }
        let bytes = read_file(path)?;
        if bytes.len() < HEADER + 16 || !bytes.starts_with(MAGIC) {
            return Err("Invalid or unsupported vault file. Your original file is untouched.");
        }
        let salt = bytes[8..24].try_into().map_err(|_| AUTH_ERROR)?;
        let key = derive(passphrase, &salt)?;
        let nonce: [u8; 24] = bytes[24..HEADER].try_into().map_err(|_| AUTH_ERROR)?;
        let (header, payload) = bytes.split_at(HEADER);
        let mut plaintext = Zeroizing::new(payload.to_vec());
        XChaCha20Poly1305::new((&*key).into())
            .decrypt_in_place(&XNonce::from(nonce), header, &mut *plaintext)
            .map_err(|_| AUTH_ERROR)?;
        let logins = serde_json::from_slice(&plaintext).map_err(|_| AUTH_ERROR)?;
        Ok(Self {
            key,
            salt,
            logins,
            snapshot: Some(bytes),
        })
    }

    fn seal(&self, logins: &[Login]) -> Outcome<Vec<u8>> {
        let nonce = random::<24>()?;
        let mut bytes = Vec::with_capacity(HEADER);
        bytes.extend_from_slice(MAGIC);
        bytes.extend_from_slice(&self.salt);
        bytes.extend_from_slice(&nonce);
        // Avoid leaving old plaintext allocations behind when the JSON buffer grows.
        // Count the exact output length first and allow space for the AEAD tag.
        let mut size = ByteCount(0);
        serde_json::to_writer(&mut size, logins).map_err(|_| TOO_BIG)?;
        let mut payload = Zeroizing::new(Vec::with_capacity(size.0 + 16));
        serde_json::to_writer(&mut *payload, logins).map_err(|_| WRITE_ERROR)?;
        XChaCha20Poly1305::new((&*self.key).into())
            .encrypt_in_place(&XNonce::from(nonce), &bytes, &mut *payload)
            .map_err(|_| WRITE_ERROR)?;
        bytes.extend_from_slice(&payload);
        Ok(bytes)
    }

    // Only advance the live session after a successful same-directory atomic replacement.
    fn commit(&mut self, root: &Path, logins: Vec<Login>) -> Outcome<()> {
        let bytes = self.seal(&logins)?;
        let path = root.join(FILE);
        let lock = OpenOptions::new()
            .create(true)
            .truncate(false)
            .read(true)
            .write(true)
            .open(root.join("vault.lock"))
            .map_err(|_| WRITE_ERROR)?;
        lock.try_lock()
            .map_err(|_| "Another window is saving. Please try again.")?;
        if let Some(snapshot) = &self.snapshot
            && &read_file(&path)? != snapshot
        {
            return Err(CONFLICT);
        }
        let mut pending = tempfile::NamedTempFile::new_in(root).map_err(|_| WRITE_ERROR)?;
        pending
            .write_all(&bytes)
            .and_then(|_| pending.as_file().sync_all())
            .map_err(|_| WRITE_ERROR)?;
        if self.snapshot.is_none() {
            pending.persist_noclobber(path).map_err(|e| {
                if e.error.kind() == std::io::ErrorKind::AlreadyExists {
                    CONFLICT
                } else {
                    WRITE_ERROR
                }
            })?;
        } else {
            pending.persist(path).map_err(|_| WRITE_ERROR)?;
        }
        self.snapshot = Some(bytes);
        self.logins = logins;
        Ok(())
    }
}

struct ByteCount(usize);

impl Write for ByteCount {
    fn write(&mut self, data: &[u8]) -> std::io::Result<usize> {
        if data.len() > MAX_SIZE - HEADER - 16 - self.0 {
            return Err(std::io::Error::other(TOO_BIG));
        }
        self.0 += data.len();
        Ok(data.len())
    }

    fn flush(&mut self) -> std::io::Result<()> {
        Ok(())
    }
}

#[derive(Default)]
struct Editor {
    login: Login,
    index: Option<usize>,
    removing: bool,
    revealed_until: Option<Instant>,
}

#[derive(Default)]
pub struct Vault {
    imported: Option<(usize, usize)>,
    tab: Option<u64>,
    last_action: Option<Instant>,
    create: Option<bool>,
    passphrase: Secret,
    confirm: Secret,
    pending: Option<Receiver<Outcome<Session>>>,
    session: Option<Session>,
    query: Secret,
    editor: Option<Editor>,
    message: Option<&'static str>,
}

impl Browser {
    pub fn vault_tick(&mut self, ctx: &Context) {
        if self.panel != Panel::Vault {
            if self.vault.tab.is_some() {
                self.vault = Vault::default();
            }
            return;
        }
        let tab = self.tabs[self.active].id;
        self.vault.check_lock(ctx, tab);
    }

    pub fn vault_panel(&mut self, ui: &mut Ui) {
        // Check before painting, even if a keyboard shortcut just changed the active tab.
        self.vault_tick(ui.ctx());
        let t = self.theme();
        self.vault.render(ui, t, &self.root);
    }
}

// Password widgets block copy, but egui also retains an undo history unless cleared.
fn input(ui: &mut Ui, value: &mut String, label: &'static str, password: bool) -> Response {
    let mut field = TextEdit::singleline(value)
        .id_salt(("vault", label))
        .hint_text(label)
        .desired_width(f32::INFINITY)
        .margin(Margin::symmetric(10, 8))
        .password(password)
        .show(ui);
    field.state.clear_undoer();
    field.state.store(ui.ctx(), field.response.id);
    field.response
}

impl Vault {
    fn check_lock(&mut self, ctx: &Context, tab: u64) {
        let now = Instant::now();
        if self.tab != Some(tab)
            || self
                .last_action
                .is_some_and(|last| now.duration_since(last) >= IDLE)
        {
            *self = Self {
                tab: Some(tab),
                last_action: Some(now),
                ..Default::default()
            };
        }
        let action = ctx.input(|i| {
            i.events.iter().any(|e| {
                matches!(
                    e,
                    egui::Event::PointerButton { pressed: true, .. }
                        | egui::Event::Text(_)
                        | egui::Event::Paste(_)
                        | egui::Event::Key { pressed: true, .. }
                )
            })
        });
        if action {
            self.last_action = Some(now);
        }
        if let Some(last) = self.last_action {
            ctx.request_repaint_after(IDLE.saturating_sub(now.duration_since(last)));
        }
        if let Some(editor) = &mut self.editor
            && let Some(until) = editor.revealed_until
        {
            if now >= until || !ctx.input(|i| i.focused) {
                editor.revealed_until = None;
            } else {
                ctx.request_repaint_after(until - now);
            }
        }
    }

    fn begin(&mut self, ctx: &Context, path: PathBuf, create: bool) -> Outcome<()> {
        if create && self.passphrase.trim().chars().count() < 12 {
            return Err("Choose a passphrase of at least 12 characters.");
        }
        if create && self.passphrase != self.confirm {
            return Err("The passphrases do not match.");
        }
        if self.passphrase.is_empty() {
            return Err("Enter your passphrase.");
        }
        self.message = None;
        self.confirm.zeroize();
        let passphrase = std::mem::take(&mut self.passphrase);
        let (tx, rx) = channel();
        let ctx = ctx.clone();
        std::thread::Builder::new()
            .name("vault-unlock".into())
            .spawn(move || {
                // Bound KDF memory even if a user repeatedly closes and reopens the panel.
                static DERIVING: std::sync::Mutex<()> = std::sync::Mutex::new(());
                let result = match DERIVING.try_lock() {
                    Ok(_guard) => Session::open(&path, &passphrase, create),
                    Err(_) => Err("A vault operation is in progress. Please try again."),
                };
                drop(passphrase);
                // Dropping the receiver on lock discards any result, including new vaults.
                if tx.send(result).is_ok() {
                    ctx.request_repaint();
                }
            })
            .map_err(|_| "Could not start the vault worker.")?;
        self.pending = Some(rx);
        Ok(())
    }

    fn receive(&mut self, root: &Path) -> Outcome<()> {
        let Some(rx) = &self.pending else {
            return Ok(());
        };
        let result = match rx.try_recv() {
            Ok(session) => session,
            Err(TryRecvError::Empty) => return Ok(()),
            Err(TryRecvError::Disconnected) => Err("Could not unlock the vault."),
        };
        self.pending = None;
        self.create = None;
        let mut session = result?;
        if session.snapshot.is_none() {
            session.commit(root, Vec::new())?;
        }
        self.session = Some(session);
        self.message = None;
        Ok(())
    }

    fn render(&mut self, ui: &mut Ui, t: Theme, root: &Path) {
        if let Err(message) = self.receive(root) {
            self.message = Some(message);
        }
        if self.pending.is_some() {
            ui.horizontal(|ui| {
                ui.spinner();
                ui.label("Deriving your key on this device…");
            });
            return;
        }
        if self.session.is_none() {
            self.locked(ui, t, root);
        } else {
            let lock = ui
                .horizontal(|ui| {
                    let add = self.editor.is_none() && primary(ui, "New login", t.accent);
                    if add {
                        self.editor = Some(Editor::default());
                        self.message = None;
                    }
                    ui.with_layout(Layout::right_to_left(Align::Center), |ui| {
                        ui.button("Lock now").clicked()
                    })
                    .inner
                })
                .inner;
            if lock {
                *self = Self::default();
                return;
            }
            hint(ui, "Locks when you leave or after 2 minutes idle.");
            ui.add_space(6.);
            if self.editor.is_some() {
                self.edit(ui, t, root);
            } else {
                if ui.button("Import CSV…").clicked() {
                    self.message = None;
                    self.imported = None;
                    match import::choose(self.session.as_mut().unwrap(), root) {
                        Ok(n) => self.imported = n,
                        Err(e) => self.message = Some(e),
                    }
                }
                hint(
                    ui,
                    "Exported CSV files contain readable passwords. Remove the export after checking your import.",
                );
                if let Some((a, s)) = self.imported {
                    ui.label(format!(
                        "Added {a} logins. Skipped {s} duplicates or unsupported rows."
                    ));
                }
                self.list(ui, t);
            }
        }
        if let Some(message) = self.message {
            ui.add_space(6.);
            ui.colored_label(ui.visuals().error_fg_color, message);
        }
    }

    fn locked(&mut self, ui: &mut Ui, t: Theme, root: &Path) {
        let path = root.join(FILE);
        let focus = self.create.is_none();
        let create = match self.create {
            Some(create) => create,
            None => match path.try_exists() {
                Ok(exists) => {
                    self.create = Some(!exists);
                    !exists
                }
                Err(_) => {
                    self.message = Some(READ_ERROR);
                    return;
                }
            },
        };
        section(
            ui,
            if create {
                "Create a local vault"
            } else {
                "Vault locked"
            },
        );
        hint(
            ui,
            "Encrypted on this device. No account, sync or automatic password capture.",
        );
        ui.add_space(8.);
        let first = input(ui, &mut self.passphrase, "Vault passphrase", true);
        if focus {
            first.request_focus();
        }
        let enter = ui.input(|i| i.key_pressed(Key::Enter));
        let submit = if create {
            let second = input(ui, &mut self.confirm, "Repeat passphrase", true);
            if first.lost_focus() && enter {
                second.request_focus();
            }
            hint(
                ui,
                "Use at least 12 characters. If you forget this passphrase, there is no recovery.",
            );
            second.lost_focus() && enter
        } else {
            first.lost_focus() && enter
        };
        ui.add_space(6.);
        if (primary(ui, if create { "Create vault" } else { "Unlock" }, t.accent) || submit)
            && let Err(message) = self.begin(ui.ctx(), path, create)
        {
            self.message = Some(message);
        }
    }

    fn list(&mut self, ui: &mut Ui, t: Theme) {
        let Some(session) = &self.session else { return };
        if session.logins.is_empty() {
            section(ui, "No saved logins yet");
            hint(ui, "Add a login to store a password or generate a new one.");
            return;
        }
        input(ui, &mut self.query, "Search sites or usernames", false);
        let search = Zeroizing::new(self.query.trim().to_lowercase());
        let mut found = false;
        for (index, login) in session.logins.iter().enumerate() {
            if !search.is_empty()
                && !login.site.to_lowercase().contains(search.as_str())
                && !login.username.to_lowercase().contains(search.as_str())
            {
                continue;
            }
            found = true;
            let (r, response) =
                ui.allocate_exact_size(vec2(ui.available_width(), 52.), Sense::click());
            if !ui.is_rect_visible(r) {
                continue;
            }
            let response = response.on_hover_cursor(CursorIcon::PointingHand);
            let painter = ui.painter();
            if response.hovered() || response.has_focus() {
                painter.rect_filled(r, 8., t.hover);
            }
            left(
                painter,
                r.left_top() + vec2(9., 16.),
                &login.site,
                bold(14.),
                t.fg,
                r.width() - 18.,
            );
            left(
                painter,
                r.left_top() + vec2(9., 35.),
                &login.username,
                FontId::proportional(13.),
                t.dim,
                r.width() - 18.,
            );
            if response.clicked() {
                self.editor = Some(Editor {
                    login: login.clone(),
                    index: Some(index),
                    ..Default::default()
                });
                self.message = None;
                break;
            }
        }
        if !found {
            hint(ui, "No matching logins.");
        }
    }

    fn edit(&mut self, ui: &mut Ui, t: Theme, root: &Path) {
        let Some(editor) = &mut self.editor else {
            return;
        };
        let mut save = false;
        let mut remove = false;
        let mut cancel = false;
        if editor.removing {
            section(ui, "Delete this login?");
            ui.add(Label::new(&editor.login.site).truncate());
            hint(
                ui,
                "This permanently removes the saved entry from your vault.",
            );
            ui.horizontal(|ui| {
                remove = ui.button("Delete login").clicked();
                if ui.button("Keep").clicked() {
                    editor.removing = false;
                }
            });
        } else {
            section(
                ui,
                if editor.index.is_some() {
                    "Saved login"
                } else {
                    "Add a login"
                },
            );
            input(ui, &mut editor.login.site, "Site or service", false);
            input(ui, &mut editor.login.username, "Username or email", false);
            if input(ui, &mut editor.login.password, "Password", true).changed() {
                editor.revealed_until = None;
            }
            ui.horizontal(|ui| {
                let show = editor.revealed_until.is_some();
                if ui
                    .add_enabled(
                        !editor.login.password.is_empty(),
                        Button::new(if show { "Hide" } else { "Reveal for 15s" }),
                    )
                    .clicked()
                {
                    editor.revealed_until =
                        (!show).then(|| Instant::now() + Duration::from_secs(15));
                }
                if ui
                    .button("Generate")
                    .on_hover_text("Replace the draft password with 24 random characters")
                    .clicked()
                {
                    editor.revealed_until = None;
                    match generate() {
                        Ok(new) => {
                            editor.login.password.zeroize();
                            editor.login.password = new;
                        }
                        Err(message) => self.message = Some(message),
                    }
                }
            });
            if editor.revealed_until.is_some() {
                ui.add(
                    Label::new(RichText::new(&editor.login.password).monospace().size(16.))
                        .wrap()
                        .selectable(false),
                );
            }
            hint(
                ui,
                "Reveal only in private. Anyone watching your screen can see the password.",
            );
            ui.add_space(8.);
            ui.horizontal(|ui| {
                save = primary(ui, "Save", t.accent);
                cancel = ui.button("Cancel").clicked();
                if editor.index.is_some() && ui.button("Delete…").clicked() {
                    editor.revealed_until = None;
                    editor.removing = true;
                    self.message = None;
                }
            });
        }
        if cancel {
            self.editor = None;
            self.message = None;
        } else if save || remove {
            self.message = self.apply(root, remove).err();
        }
    }

    fn apply(&mut self, root: &Path, remove: bool) -> Outcome<()> {
        let (Some(editor), Some(session)) = (&self.editor, &mut self.session) else {
            return Err("Unlock the vault first.");
        };
        let mut next = session.logins.clone();
        if remove {
            let index = editor.index.filter(|&i| i < next.len()).ok_or(CONFLICT)?;
            next.remove(index);
        } else {
            if editor.login.site.trim().is_empty() || editor.login.password.is_empty() {
                return Err("Enter a site and a password.");
            }
            let mut login = editor.login.clone();
            login.site = login.site.trim().to_owned();
            if let Some(index) = editor.index {
                *next.get_mut(index).ok_or(CONFLICT)? = login;
            } else {
                next.insert(0, login);
            }
        }
        session.commit(root, next)?;
        self.editor = None;
        self.query.zeroize();
        Ok(())
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use tempfile::tempdir;

    const PASS: &str = "twelve synthetic login words";

    #[test]
    fn import_csv_is_local_and_non_destructive() {
        let dir = tempdir().unwrap();
        let mut v = session();
        let rows=b"name,url,username,password,note\nSite,https://example.test/,abc,\"a,b\",ok\nDuplicate,https://example.test/,abc,replacement,\nInvalid,file:///tmp,user,no,\n";
        assert_eq!(import::merge(&mut v, dir.path(), rows), Ok((1, 2)));
        assert_eq!(v.logins.last().unwrap().password, "a,b");
        assert_eq!(import::merge(&mut v, dir.path(), rows), Ok((0, 3)));
        assert!(import::merge(&mut v, dir.path(), b"url,password\nhttps://x.test/,abc").is_err());
        let sealed = std::fs::read(dir.path().join(FILE)).unwrap();
        assert!(!sealed.windows(12).any(|s| s == b"example.test"));
    }
    fn sample() -> Login {
        Login {
            site: "browserust.example".into(),
            username: "test@example.invalid".into(),
            password: "A private value with spaces 🗝".into(),
        }
    }

    fn session() -> Session {
        Session {
            key: Zeroizing::new(random().unwrap()),
            salt: random().unwrap(),
            logins: Vec::new(),
            snapshot: None,
        }
    }

    #[test]
    fn encrypted_roundtrip_rejects_an_incorrect_passphrase_and_modified_data() {
        let root = tempdir().unwrap();
        let file = root.path().join(FILE);
        let mut created = Session::open(&file, PASS, true).unwrap();
        assert!(!file.exists());
        created.commit(root.path(), vec![sample()]).unwrap();
        let first = read_file(&file).unwrap();
        let entry = sample();
        for secret in [PASS, &entry.site, &entry.username, &entry.password] {
            assert!(
                !first
                    .windows(secret.len())
                    .any(|window| window == secret.as_bytes())
            );
        }
        let mut reopened = Session::open(&file, PASS, false).unwrap();
        assert_eq!(reopened.logins[0].password, entry.password);
        reopened.commit(root.path(), vec![sample()]).unwrap();
        let mut second = read_file(&file).unwrap();
        assert_eq!(&second[..24], &first[..24]);
        assert_ne!(&second[24..HEADER], &first[24..HEADER]);
        assert!(matches!(
            Session::open(&file, "bad", false),
            Err(AUTH_ERROR)
        ));
        second[HEADER] ^= 1;
        std::fs::write(&file, &second).unwrap();
        assert!(matches!(Session::open(&file, PASS, false), Err(AUTH_ERROR)));
        assert_eq!(read_file(&file).unwrap(), second);
    }

    #[test]
    fn no_overwrite_on_collision_or_concurrent_edit() {
        let dir = tempdir().unwrap();
        let root = dir.path();
        let file = root.join(FILE);
        let mut a = session();
        a.commit(root, vec![sample()]).unwrap();
        let before = read_file(&file).unwrap();
        assert_eq!(session().commit(root, Vec::new()), Err(CONFLICT));
        assert_eq!(read_file(&file).unwrap(), before);
        std::fs::write(&file, b"other content").unwrap();
        assert_eq!(a.commit(root, Vec::new()), Err(CONFLICT));
        assert_eq!(a.logins[0].site, sample().site);
        assert_eq!(read_file(&file).unwrap(), b"other content");
        assert!(Session::open(&file, PASS, false).is_err());
    }

    #[test]
    fn file_size_limit_checked_before_kdf() {
        let dir = tempdir().unwrap();
        let file = dir.path().join(FILE);
        File::create(&file)
            .unwrap()
            .set_len(MAX_SIZE as u64 + 1)
            .unwrap();
        assert!(matches!(Session::open(&file, PASS, false), Err(TOO_BIG)));
    }

    #[test]
    fn editor_validates_creates_updates_and_deletes() {
        let dir = tempdir().unwrap();
        let mut vault = Vault {
            session: Some(session()),
            editor: Some(Editor::default()),
            ..Default::default()
        };
        assert!(vault.apply(dir.path(), false).is_err());
        assert!(!dir.path().join(FILE).exists());
        vault.editor.as_mut().unwrap().login = sample();
        vault.apply(dir.path(), false).unwrap();
        assert_eq!(vault.session.as_ref().unwrap().logins.len(), 1);
        assert!(vault.editor.is_none());

        let mut login = sample();
        login.password = generate().unwrap();
        assert_eq!(login.password.len(), 24);
        assert!(
            login
                .password
                .chars()
                .all(|c| c.is_ascii_alphanumeric() || matches!(c, '-' | '_'))
        );
        vault.editor = Some(Editor {
            index: Some(0),
            login: login.clone(),
            ..Default::default()
        });
        vault.apply(dir.path(), false).unwrap();
        assert_eq!(
            vault.session.as_ref().unwrap().logins[0].password,
            login.password
        );
        vault.editor = Some(Editor {
            index: Some(0),
            login,
            removing: true,
            ..Default::default()
        });
        vault.apply(dir.path(), true).unwrap();
        assert!(vault.session.as_ref().unwrap().logins.is_empty());
    }

    #[test]
    fn idle_lock_and_panel_or_tab_exit_clear_sensitive_state() {
        let ctx = Context::default();
        let dir = tempdir().unwrap();
        let mut browser = Browser::new(&ctx, dir.path().into(), false);
        browser.panel(Panel::Vault);
        browser.vault_tick(&ctx);
        browser.vault.session = Some(session());
        browser.vault.editor = Some(Editor {
            revealed_until: Some(Instant::now()),
            ..Default::default()
        });
        browser.vault_tick(&ctx);
        assert!(
            browser
                .vault
                .editor
                .as_ref()
                .unwrap()
                .revealed_until
                .is_none()
        );
        browser.vault.last_action = Some(Instant::now() - IDLE);
        browser.vault_tick(&ctx);
        assert!(browser.vault.session.is_none());
        assert!(browser.vault.editor.is_none());

        browser.vault.session = Some(session());
        browser.vault.tab = Some(u64::MAX);
        browser.vault_tick(&ctx);
        assert!(browser.vault.session.is_none());
        let (sender, receiver) = channel();
        browser.vault.pending = Some(receiver);
        browser.vault.passphrase.push_str(PASS);
        browser.panel(Panel::Web);
        browser.vault_tick(&ctx);
        assert!(browser.vault.passphrase.is_empty());
        assert!(sender.send(Ok(session())).is_err());
        assert!(!dir.path().join(FILE).exists());
    }

    #[test]
    fn keyboard_creation_runs_in_background_then_locks_without_profile_secrets() {
        let ctx = Context::default();
        let dir = tempdir().unwrap();
        let mut browser = Browser::new(&ctx, dir.path().into(), false);
        browser.panel(Panel::Vault);
        let frame = |browser: &mut Browser, events| {
            let input = RawInput {
                screen_rect: Some(Rect::from_min_size(Pos2::ZERO, vec2(1200., 800.))),
                focused: true,
                events,
                ..Default::default()
            };
            let output = ctx.run(input, |ctx| {
                browser.draw(ctx);
                browser.vault_tick(ctx);
            });
            assert!(
                !output
                    .platform_output
                    .commands
                    .iter()
                    .any(|c| matches!(c, OutputCommand::CopyText(_)))
            );
        };
        let enter = |pressed| egui::Event::Key {
            key: Key::Enter,
            physical_key: None,
            pressed,
            repeat: false,
            modifiers: Modifiers::NONE,
        };
        frame(&mut browser, vec![]);
        frame(&mut browser, vec![egui::Event::Text(PASS.into())]);
        assert_eq!(browser.vault.passphrase.as_str(), PASS);
        frame(
            &mut browser,
            vec![
                egui::Event::Key {
                    key: Key::A,
                    physical_key: None,
                    pressed: true,
                    repeat: false,
                    modifiers: Modifiers::COMMAND,
                },
                egui::Event::Copy,
            ],
        );
        frame(&mut browser, vec![enter(true)]);
        frame(&mut browser, vec![enter(false)]);
        frame(&mut browser, vec![egui::Event::Text(PASS.into())]);
        assert_eq!(browser.vault.confirm.as_str(), PASS);
        frame(&mut browser, vec![enter(true)]);
        assert!(browser.vault.passphrase.is_empty() && browser.vault.confirm.is_empty());
        assert!(browser.vault.pending.is_some());
        let deadline = Instant::now() + Duration::from_secs(30);
        while browser.vault.pending.is_some() && Instant::now() < deadline {
            std::thread::sleep(Duration::from_millis(10));
            browser.vault.receive(dir.path()).unwrap();
        }
        assert!(browser.vault.session.is_some());
        browser.vault.editor = Some(Editor {
            login: sample(),
            ..Default::default()
        });
        frame(&mut browser, vec![enter(false)]);
        browser.vault.apply(dir.path(), false).unwrap();
        let profile = serde_json::to_string(&browser.data).unwrap();
        for secret in [PASS, &sample().site, &sample().username, &sample().password] {
            assert!(!profile.contains(secret));
        }
        browser.panel(Panel::Web);
        frame(&mut browser, vec![]);
        assert!(browser.vault.session.is_none());
    }

    #[test]
    fn mismatched_or_short_passphrases_do_not_initialize_a_vault() {
        let ctx = Context::default();
        let dir = tempdir().unwrap();
        let path = dir.path().join(FILE);
        let mut vault = Vault::default();
        vault.passphrase.push_str("short");
        vault.confirm.push_str("short");
        assert!(vault.begin(&ctx, path.clone(), true).is_err());
        vault.passphrase.push_str(PASS);
        assert!(vault.begin(&ctx, path.clone(), true).is_err());
        assert!(vault.pending.is_none());
        assert!(!path.exists());
    }
}
