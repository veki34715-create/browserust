//! Only CSV files explicitly chosen by the user after unlocking. No engine login stores.
use super::*;
const INVALID: &str = "Choose a password CSV with URL, username and password columns.";
pub(super) fn merge(session: &mut Session, root: &Path, input: &[u8]) -> Outcome<(usize, usize)> {
    if input.len() > MAX_SIZE {
        return Err(TOO_BIG);
    }
    let mut csv = csv::ReaderBuilder::new().from_reader(input);
    let headers = csv.headers().map_err(|_| INVALID)?;
    if headers.len() > 48 {
        return Err(INVALID);
    }
    let find = |keys: &[&str]| {
        headers
            .iter()
            .position(|v| keys.iter().any(|k| k.eq_ignore_ascii_case(v.trim())))
            .ok_or(INVALID)
    };
    let origin = find(&["url", "website", "login_uri", "origin"])?;
    let account = find(&["username", "login_username", "user name"])?;
    let secret = find(&["password", "login_password"])?;
    let mut next = session.logins.clone();
    let mut skipped = 0;
    let mut seen = std::collections::HashSet::new();
    fn id(site: &str, user: &str) -> [u8; 32] {
        use sha2::{Digest, Sha256};
        let mut state = Sha256::new();
        state.update(site.len().to_le_bytes());
        state.update(site.as_bytes());
        state.update(user.as_bytes());
        state.finalize().into()
    }
    for entry in &next {
        seen.insert(id(&entry.site, &entry.username));
    }
    for (i, row) in csv.records().enumerate() {
        if i >= 10000 {
            return Err("Import up to 10,000 logins per file.");
        }
        let row = row.map_err(|_| INVALID)?;
        let site = row[origin].trim();
        let user = &row[account];
        let password = &row[secret];
        if !allowed(site)
            || site.len() > 8192
            || user.len() > 4096
            || password.is_empty()
            || password.len() > 32768
            || !seen.insert(id(site, user))
        {
            skipped += 1;
            continue;
        }
        next.push(Login {
            site: site.into(),
            username: user.into(),
            password: password.into(),
        });
    }
    let added = next.len() - session.logins.len();
    if added > 0 {
        session.commit(root, next)?
    }
    Ok((added, skipped))
}
pub(super) fn choose(session: &mut Session, root: &Path) -> Outcome<Option<(usize, usize)>> {
    let Some(path) = rfd::FileDialog::new()
        .set_title("Import passwords to this unlocked vault")
        .add_filter("Password export", &["csv"])
        .pick_file()
    else {
        return Ok(None);
    };
    let file = File::open(path).map_err(|_| INVALID)?;
    let len = file.metadata().map_err(|_| INVALID)?.len();
    if len > MAX_SIZE as u64 {
        return Err(TOO_BIG);
    }
    let mut raw = Zeroizing::new(Vec::with_capacity(MAX_SIZE + 1));
    file.take(MAX_SIZE as u64 + 1)
        .read_to_end(&mut raw)
        .map_err(|_| INVALID)?;
    merge(session, root, &raw).map(Some)
}
