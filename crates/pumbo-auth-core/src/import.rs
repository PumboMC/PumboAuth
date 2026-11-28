//! Import of accounts from a CSV export of another login plugin: `nickname,hash`
//! rows, the hash in one of the formats of [`crate::hashing`].

use crate::hashing::is_valid;

#[derive(Debug, Clone, PartialEq, Eq)]
pub struct ImportRow {
    pub name: String,
    pub hash: String,
}

#[derive(Debug, Default, Clone, PartialEq, Eq)]
pub struct ImportResult {
    pub rows: Vec<ImportRow>,
    /// Lines that are not a nickname with a hash PumboAuth can check.
    pub invalid: u32,
}

/// Parses an export like `sqlite3 -csv <database> "SELECT realname, password FROM <table>"`.
/// Accepts `,`, `;` or tab separators, fields in double quotes and a header
/// row. A hash with the separator in it (argon2 has commas) may stand without
/// quotes, and columns after the hash are left out.
pub fn parse_csv(text: &str) -> ImportResult {
    let mut out = ImportResult::default();
    let mut first = true;
    for line in text.lines() {
        let line = line.trim().trim_start_matches('\u{feff}');
        if line.is_empty() || line.starts_with('#') {
            continue;
        }
        let header = std::mem::take(&mut first);
        let sep = ['\t', ';', ','].into_iter().find(|s| line.contains(*s));
        let Some(sep) = sep else {
            out.invalid += 1;
            continue;
        };
        let cols = fields(line, sep);
        let name = cols.first().map(String::as_str).unwrap_or_default();
        let hash = (2..=cols.len())
            .rev()
            .map(|end| cols.get(1..end).unwrap_or_default().join(&sep.to_string()))
            .find(|h| is_valid(h));
        match hash {
            Some(hash) if !name.is_empty() && !name.contains(char::is_whitespace) => {
                out.rows.push(ImportRow { name: name.to_string(), hash });
            }
            // A first line of words only, such as "realname,password".
            None if header
                && cols.iter().all(|c| !c.is_empty() && c.chars().all(|ch| ch.is_alphabetic() || ch == '_')) => {}
            _ => out.invalid += 1,
        }
    }
    out
}

/// The fields of a line split at `sep`; a field in double quotes may hold the
/// separator, and `""` in it is one quote.
fn fields(line: &str, sep: char) -> Vec<String> {
    let mut out = Vec::new();
    let mut cur = String::new();
    let mut quoted = false;
    let mut chars = line.chars().peekable();
    while let Some(c) = chars.next() {
        match c {
            '"' if quoted && chars.peek() == Some(&'"') => {
                cur.push('"');
                chars.next();
            }
            '"' => quoted = !quoted,
            c if c == sep && !quoted => out.push(std::mem::take(&mut cur)),
            c => cur.push(c),
        }
    }
    out.push(cur);
    out.into_iter().map(|f| f.trim().to_string()).collect()
}

#[cfg(test)]
mod tests {
    use super::*;

    const BCRYPT: &str = "$2y$05$oac08OAD6QQQAftaNoKgLeRMW9f5V/AMQ60X77jtjS9NvH5k9qgIa";
    const ARGON2: &str =
        "$argon2id$v=19$m=19456,t=2,p=1$AQIDBAUGBwgJCgsMDQ4PEA$B+fhRLf+/pgEIF4pYfxUbTWe0UEkCxvetxUL2vm3E30";

    #[test]
    fn parses_exports() {
        let csv = format!(
            "realname,password\n\"Steve\",\"$SHA$abc$7eea1a3165d1bf71483f6a0fe371becbdfbab9e6d70ca0480b4ff5baadbcf881\"\nAlex;{BCRYPT}\n\nbroken line\nBob,plain\n"
        );
        let r = parse_csv(&csv);
        assert_eq!(r.rows.len(), 2);
        assert_eq!(r.rows[0].name, "Steve");
        assert!(r.rows[1].hash.starts_with("$2y$"));
        assert_eq!(r.invalid, 2);
    }

    #[test]
    fn argon2_hashes_keep_their_commas() {
        let r = parse_csv(&format!("Steve,{ARGON2}\n\"Alex\",\"{ARGON2}\"\nAnn\t{ARGON2}\n"));
        assert_eq!(r.invalid, 0, "{r:?}");
        assert!(r.rows.iter().all(|row| row.hash == ARGON2), "{r:?}");
        // a cut hash is not a hash
        let r = parse_csv("Steve,$argon2id$v=19$m=1024\n");
        assert_eq!((r.rows.len(), r.invalid), (0, 1));
    }

    #[test]
    fn columns_after_the_hash_are_left_out() {
        let r = parse_csv(&format!("Steve,{BCRYPT},steve@example.com,1700000000\nAlex,{ARGON2},alex@example.com\n"));
        assert_eq!(
            r.rows,
            vec![
                ImportRow { name: "Steve".into(), hash: BCRYPT.into() },
                ImportRow { name: "Alex".into(), hash: ARGON2.into() },
            ]
        );
    }

    #[test]
    fn a_first_line_with_a_bad_hash_is_counted() {
        let r = parse_csv(&format!("Steve,$2y$05$broken\nAlex,{BCRYPT}\n"));
        assert_eq!((r.rows.len(), r.invalid), (1, 1));
        assert_eq!(parse_csv(&format!("\u{feff}username;password_hash\nAlex;{BCRYPT}\n")).invalid, 0);
    }
}
