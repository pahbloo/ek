//! The approved policy: `.ek/policy.toml` may only change with a human's
//! approval.
//!
//! `ek policy approve` stores the SHA-256 of the policy in ek's config
//! directory on the host, outside the repository and never mounted in the
//! cage. Before the cage or the interview runs, and while the cage runs, ek
//! compares the policy with that hash. On a difference everything stops and
//! a question opens for a human.

use std::fs;
use std::path::{Path, PathBuf};

const POLICY: &str = ".ek/policy.toml";

/// Opened (once) when the policy differs from the approved one.
pub const QUESTION: &str = "The policy in .ek/policy.toml changed without approval, so ek stopped: \
no cage and no model calls. Review the change; if it is right, run 'ek policy approve', \
if not, restore the file and answer this question. Approving answers it for you.";

// ------------------------------------------------------------------ SHA-256

const K: [u32; 64] = [
    0x428a2f98, 0x71374491, 0xb5c0fbcf, 0xe9b5dba5, 0x3956c25b, 0x59f111f1, 0x923f82a4, 0xab1c5ed5,
    0xd807aa98, 0x12835b01, 0x243185be, 0x550c7dc3, 0x72be5d74, 0x80deb1fe, 0x9bdc06a7, 0xc19bf174,
    0xe49b69c1, 0xefbe4786, 0x0fc19dc6, 0x240ca1cc, 0x2de92c6f, 0x4a7484aa, 0x5cb0a9dc, 0x76f988da,
    0x983e5152, 0xa831c66d, 0xb00327c8, 0xbf597fc7, 0xc6e00bf3, 0xd5a79147, 0x06ca6351, 0x14292967,
    0x27b70a85, 0x2e1b2138, 0x4d2c6dfc, 0x53380d13, 0x650a7354, 0x766a0abb, 0x81c2c92e, 0x92722c85,
    0xa2bfe8a1, 0xa81a664b, 0xc24b8b70, 0xc76c51a3, 0xd192e819, 0xd6990624, 0xf40e3585, 0x106aa070,
    0x19a4c116, 0x1e376c08, 0x2748774c, 0x34b0bcb5, 0x391c0cb3, 0x4ed8aa4a, 0x5b9cca4f, 0x682e6ff3,
    0x748f82ee, 0x78a5636f, 0x84c87814, 0x8cc70208, 0x90befffa, 0xa4506ceb, 0xbef9a3f7, 0xc67178f2,
];

/// SHA-256 of `data` as lowercase hex (FIPS 180-4).
pub fn sha256_hex(data: &[u8]) -> String {
    let mut h: [u32; 8] = [
        0x6a09e667, 0xbb67ae85, 0x3c6ef372, 0xa54ff53a, 0x510e527f, 0x9b05688c, 0x1f83d9ab,
        0x5be0cd19,
    ];
    let mut msg = data.to_vec();
    msg.push(0x80);
    while msg.len() % 64 != 56 {
        msg.push(0);
    }
    msg.extend_from_slice(&((data.len() as u64).wrapping_mul(8)).to_be_bytes());
    for block in msg.chunks(64) {
        let mut w = [0u32; 64];
        for (i, word) in block.chunks(4).enumerate() {
            w[i] = u32::from_be_bytes([word[0], word[1], word[2], word[3]]);
        }
        for i in 16..64 {
            let s0 = w[i - 15].rotate_right(7) ^ w[i - 15].rotate_right(18) ^ (w[i - 15] >> 3);
            let s1 = w[i - 2].rotate_right(17) ^ w[i - 2].rotate_right(19) ^ (w[i - 2] >> 10);
            w[i] = w[i - 16]
                .wrapping_add(s0)
                .wrapping_add(w[i - 7])
                .wrapping_add(s1);
        }
        let [mut a, mut b, mut c, mut d, mut e, mut f, mut g, mut hh] = h;
        for i in 0..64 {
            let s1 = e.rotate_right(6) ^ e.rotate_right(11) ^ e.rotate_right(25);
            let ch = (e & f) ^ (!e & g);
            let t1 = hh
                .wrapping_add(s1)
                .wrapping_add(ch)
                .wrapping_add(K[i])
                .wrapping_add(w[i]);
            let s0 = a.rotate_right(2) ^ a.rotate_right(13) ^ a.rotate_right(22);
            let maj = (a & b) ^ (a & c) ^ (b & c);
            let t2 = s0.wrapping_add(maj);
            hh = g;
            g = f;
            f = e;
            e = d.wrapping_add(t1);
            d = c;
            c = b;
            b = a;
            a = t1.wrapping_add(t2);
        }
        for (x, y) in h.iter_mut().zip([a, b, c, d, e, f, g, hh]) {
            *x = x.wrapping_add(y);
        }
    }
    h.iter().map(|x| format!("{x:08x}")).collect()
}

// ------------------------------------------------------------------ policy

/// Hash of the repository's policy. Line endings are normalized, so a
/// checkout with CRLF and one with LF give the same hash.
pub fn current_hash(root: &Path) -> Result<String, String> {
    let path = root.join(POLICY);
    let text = fs::read(&path).map_err(|e| format!("{}: {e}", path.display()))?;
    let mut normalized = Vec::with_capacity(text.len());
    for (i, &byte) in text.iter().enumerate() {
        if !(byte == b'\r' && text.get(i + 1) == Some(&b'\n')) {
            normalized.push(byte);
        }
    }
    Ok(sha256_hex(&normalized))
}

/// ek's config directory on the host: `EK_CONFIG_DIR`, else `%APPDATA%\ek`
/// on Windows, else `$XDG_CONFIG_HOME/ek`, else `~/.config/ek`.
pub fn config_dir() -> Result<PathBuf, String> {
    let var = |k: &str| std::env::var_os(k).filter(|v| !v.is_empty());
    if let Some(d) = var("EK_CONFIG_DIR") {
        return Ok(PathBuf::from(d));
    }
    if cfg!(windows)
        && let Some(d) = var("APPDATA")
    {
        return Ok(PathBuf::from(d).join("ek"));
    }
    if let Some(d) = var("XDG_CONFIG_HOME") {
        return Ok(PathBuf::from(d).join("ek"));
    }
    var("HOME")
        .or_else(|| var("USERPROFILE"))
        .map(|h| PathBuf::from(h).join(".config").join("ek"))
        .ok_or_else(|| "cannot find a config directory: set EK_CONFIG_DIR".into())
}

/// Where the approved hash of this repository's policy is kept.
fn approval_file(config: &Path, root: &Path) -> Result<PathBuf, String> {
    let repo = crate::cage::host_path(root)?;
    let id = sha256_hex(repo.to_string_lossy().to_lowercase().as_bytes());
    Ok(config
        .join("approved")
        .join(format!("{}.sha256", &id[..16])))
}

/// The approved hash, if a human approved a policy for this repository.
pub fn approved_in(config: &Path, root: &Path) -> Result<Option<String>, String> {
    let file = approval_file(config, root)?;
    Ok(fs::read_to_string(file)
        .ok()
        .and_then(|t| t.split_whitespace().next().map(str::to_string)))
}

/// Records the current policy as approved and returns its hash.
pub fn approve_in(config: &Path, root: &Path) -> Result<String, String> {
    let hash = current_hash(root)?;
    let file = approval_file(config, root)?;
    if let Some(dir) = file.parent() {
        fs::create_dir_all(dir).map_err(|e| format!("{}: {e}", dir.display()))?;
    }
    let repo = crate::cage::host_path(root)?;
    fs::write(&file, format!("{hash}  {}\n", repo.display()))
        .map_err(|e| format!("{}: {e}", file.display()))?;
    // Approving is the answer to the question ek opened when it stopped.
    for id in crate::questions::open_ids_with_text(root, QUESTION).unwrap_or_default() {
        crate::questions::answer(
            root,
            &id,
            &format!("Approved with 'ek policy approve' (hash {}).", &hash[..12]),
        )?;
    }
    Ok(hash)
}

/// Ok with the approved hash when the policy is approved. Otherwise opens
/// the question (unless it is already open) and returns why ek stopped.
pub fn check_in(config: &Path, root: &Path) -> Result<String, String> {
    let current = current_hash(root)?;
    match approved_in(config, root)? {
        Some(ok) if ok == current => Ok(ok),
        approved => {
            let id = open_question(root)?;
            let why = if approved.is_none() {
                "no policy is approved for this repository"
            } else {
                ".ek/policy.toml changed without approval"
            };
            Err(format!(
                "{why}. Review .ek/policy.toml and run 'ek policy approve' (question {id})."
            ))
        }
    }
}

/// Opens the policy question for a human, or returns the open one.
pub fn open_question(root: &Path) -> Result<String, String> {
    let open = crate::questions::open_ids_with_text(root, QUESTION)?;
    match open.into_iter().next() {
        Some(id) => Ok(id),
        None => crate::questions::ask(root, "ek", "human", QUESTION),
    }
}

pub fn approved(root: &Path) -> Result<Option<String>, String> {
    approved_in(&config_dir()?, root)
}

pub fn approve(root: &Path) -> Result<String, String> {
    approve_in(&config_dir()?, root)
}

pub fn check(root: &Path) -> Result<String, String> {
    check_in(&config_dir()?, root)
}

/// `ek policy`: is the current policy approved?
pub fn status(root: &Path) -> Result<(), String> {
    let current = current_hash(root)?;
    match approved(root)? {
        Some(ok) if ok == current => println!("Policy approved ({}).", &current[..12]),
        Some(ok) => println!(
            "Policy changed without approval: approved {}, now {}. \
             Review .ek/policy.toml and run 'ek policy approve'.",
            &ok[..12.min(ok.len())],
            &current[..12]
        ),
        None => println!("No approved policy. Review .ek/policy.toml and run 'ek policy approve'."),
    }
    Ok(())
}

#[cfg(test)]
mod tests {
    use super::*;

    fn repo(name: &str, policy: &str) -> (PathBuf, PathBuf) {
        let d = crate::questions::tests::temp_dir(name);
        fs::create_dir_all(d.join(".ek/questions")).unwrap();
        fs::write(d.join(POLICY), policy).unwrap();
        let config = crate::questions::tests::temp_dir(&format!("{name}-config"));
        (d, config)
    }

    #[test]
    fn sha256_matches_the_standard_vectors() {
        assert_eq!(
            sha256_hex(b""),
            "e3b0c44298fc1c149afbf4c8996fb92427ae41e4649b934ca495991b7852b855"
        );
        assert_eq!(
            sha256_hex(b"abc"),
            "ba7816bf8f01cfea414140de5dae2223b00361a396177a9cb410ff61f20015ad"
        );
        assert_eq!(
            sha256_hex(b"abcdbcdecdefdefgefghfghighijhijkijkljklmklmnlmnomnopnopq"),
            "248d6a61d20638b8e5c026930c3e6039a33ce45964ff2167f6ecedd419db06c1"
        );
        assert_eq!(
            sha256_hex(&[b'a'; 1_000]),
            "41edece42d63e8d9bf515a9ba6932e1c20cbc9f5a5d134645adb5db1b9737ea3"
        );
    }

    #[test]
    fn line_endings_do_not_change_the_hash() {
        let (lf, _) = repo("policy-lf", "[cost]\ncap_per_day = 1\n");
        let (crlf, _) = repo("policy-crlf", "[cost]\r\ncap_per_day = 1\r\n");
        assert_eq!(current_hash(&lf).unwrap(), current_hash(&crlf).unwrap());
    }

    #[test]
    fn approved_policy_passes_and_is_kept_outside_the_repository() {
        let (d, config) = repo("policy-ok", "[cost]\ncap_per_day = 1\n");
        let hash = approve_in(&config, &d).unwrap();
        assert_eq!(check_in(&config, &d).unwrap(), hash);
        let stored = fs::read_dir(config.join("approved")).unwrap().count();
        assert_eq!(stored, 1);
        assert!(crate::questions::summaries(&d).unwrap().is_empty());
    }

    #[test]
    fn unapproved_change_stops_and_opens_one_question() {
        let (d, config) = repo("policy-changed", "[cost]\ncap_per_day = 1\n");
        approve_in(&config, &d).unwrap();
        fs::write(d.join(POLICY), "[cost]\ncap_per_day = 1000\n").unwrap();
        let err = check_in(&config, &d).unwrap_err();
        assert!(err.contains("changed without approval"), "{err}");
        assert!(check_in(&config, &d).is_err());
        let qs = crate::questions::summaries(&d).unwrap();
        assert_eq!(qs.len(), 1, "the question opens once");
        assert_eq!(qs[0].text, QUESTION);
        // A human approves the change: ek runs again and the question closes.
        approve_in(&config, &d).unwrap();
        assert!(check_in(&config, &d).is_ok());
        let qs = crate::questions::summaries(&d).unwrap();
        assert_eq!(qs[0].status, "answered");
        assert!(qs[0].answer.contains("ek policy approve"));
    }

    #[test]
    fn no_approval_means_no_run() {
        let (d, config) = repo("policy-none", "[cost]\n");
        let err = check_in(&config, &d).unwrap_err();
        assert!(err.contains("no policy is approved"), "{err}");
    }

    #[test]
    fn each_repository_has_its_own_approval() {
        let (a, config) = repo("policy-a", "[cost]\ncap_per_day = 1\n");
        let (b, _) = repo("policy-b", "[cost]\ncap_per_day = 1\n");
        approve_in(&config, &a).unwrap();
        assert!(check_in(&config, &b).is_err());
    }
}
