//! Lecteur du format texte « KeyValues » de Valve (`.vdf`, `.acf`).
//!
//! ```text
//! "AppState"
//! {
//!     "appid"   "367520"
//!     "name"    "Hollow Knight"
//! }
//! ```
//!
//! Tolérant : clés sans guillemets, commentaires `//`, conditions `[$WIN32]`
//! ignorées. Un fichier tronqué donne ce qui a pu être lu.

use std::collections::BTreeMap;

/// Valeur : texte ou bloc de clés. Les clés sont comparées sans tenir compte
/// de la casse (Steam mélange `LibraryFolders` et `libraryfolders`).
#[derive(Clone, Debug, PartialEq)]
pub enum Vdf {
    Str(String),
    Map(Vec<(String, Vdf)>),
}

impl Vdf {
    /// Valeur d'une clé (première trouvée, casse ignorée).
    pub fn get(&self, key: &str) -> Option<&Vdf> {
        match self {
            Vdf::Map(entries) => entries
                .iter()
                .find(|(k, _)| k.eq_ignore_ascii_case(key))
                .map(|(_, v)| v),
            Vdf::Str(_) => None,
        }
    }

    /// Suit un chemin de clés : `root.path(&["AppState", "name"])`.
    pub fn path(&self, keys: &[&str]) -> Option<&Vdf> {
        keys.iter().try_fold(self, |v, k| v.get(k))
    }

    pub fn str(&self, key: &str) -> Option<&str> {
        match self.get(key)? {
            Vdf::Str(s) => Some(s),
            Vdf::Map(_) => None,
        }
    }

    pub fn as_str(&self) -> Option<&str> {
        match self {
            Vdf::Str(s) => Some(s),
            Vdf::Map(_) => None,
        }
    }

    /// Entrées d'un bloc (vide pour un texte).
    pub fn entries(&self) -> &[(String, Vdf)] {
        match self {
            Vdf::Map(e) => e,
            Vdf::Str(_) => &[],
        }
    }

    /// Clés → textes d'un bloc, pour les tests et le débogage.
    pub fn flat(&self) -> BTreeMap<String, String> {
        self.entries()
            .iter()
            .filter_map(|(k, v)| v.as_str().map(|s| (k.clone(), s.to_string())))
            .collect()
    }
}

/// Lit un texte VDF ; la racine est un bloc qui contient les blocs de premier niveau.
pub fn parse(text: &str) -> Vdf {
    let mut tokens = Tokens {
        chars: text.chars().peekable(),
    };
    Vdf::Map(parse_entries(&mut tokens, 0))
}

enum Tok {
    Str(String),
    Open,
    Close,
}

struct Tokens<'a> {
    chars: std::iter::Peekable<std::str::Chars<'a>>,
}

impl Iterator for Tokens<'_> {
    type Item = Tok;
    fn next(&mut self) -> Option<Tok> {
        loop {
            let c = self.chars.next()?;
            match c {
                c if c.is_whitespace() => continue,
                '{' => return Some(Tok::Open),
                '}' => return Some(Tok::Close),
                '/' if self.chars.peek() == Some(&'/') => {
                    // Commentaire jusqu'à la fin de la ligne.
                    for c in self.chars.by_ref() {
                        if c == '\n' {
                            break;
                        }
                    }
                }
                '[' => {
                    // Condition de plateforme : ignorée.
                    for c in self.chars.by_ref() {
                        if c == ']' {
                            break;
                        }
                    }
                }
                '"' => {
                    let mut s = String::new();
                    while let Some(c) = self.chars.next() {
                        match c {
                            '"' => break,
                            '\\' => match self.chars.next() {
                                Some('n') => s.push('\n'),
                                Some('t') => s.push('\t'),
                                Some(other) => s.push(other),
                                None => break,
                            },
                            c => s.push(c),
                        }
                    }
                    return Some(Tok::Str(s));
                }
                c => {
                    let mut s = String::from(c);
                    while let Some(&n) = self.chars.peek() {
                        if n.is_whitespace() || n == '{' || n == '}' || n == '"' {
                            break;
                        }
                        s.push(n);
                        self.chars.next();
                    }
                    return Some(Tok::Str(s));
                }
            }
        }
    }
}

fn parse_entries(tokens: &mut Tokens, depth: usize) -> Vec<(String, Vdf)> {
    let mut out = Vec::new();
    while let Some(tok) = tokens.next() {
        let key = match tok {
            Tok::Str(k) => k,
            Tok::Close => break,
            Tok::Open => continue,
        };
        match tokens.next() {
            Some(Tok::Str(v)) => out.push((key, Vdf::Str(v))),
            // Profondeur limitée : un fichier piégé ne fait pas déborder la pile.
            Some(Tok::Open) if depth < 64 => {
                out.push((key, Vdf::Map(parse_entries(tokens, depth + 1))))
            }
            _ => break,
        }
    }
    out
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn manifeste_steam() {
        let v = parse(
            r#""AppState"
{
	"appid"		"367520"
	"name"		"Hollow Knight"
	"StateFlags"		"4"
	"installdir"		"Hollow Knight"
	"InstalledDepots"
	{
		"367521" { "manifest" "123" }
	}
}"#,
        );
        let app = v.get("appstate").unwrap();
        assert_eq!(app.str("name"), Some("Hollow Knight"));
        assert_eq!(app.str("stateflags"), Some("4"));
        assert_eq!(
            v.path(&["AppState", "InstalledDepots", "367521"])
                .and_then(|d| d.str("manifest")),
            Some("123")
        );
    }

    #[test]
    fn echappements_commentaires_et_conditions() {
        let v = parse(
            "// commentaire\n\"a\" { \"path\" \"D:\\\\Jeux\\\\Steam\" key value [$WIN32] \"q\" \"un \\\"mot\\\"\" }",
        );
        let a = v.get("a").unwrap().flat();
        assert_eq!(a["path"], r"D:\Jeux\Steam");
        assert_eq!(a["key"], "value");
        assert_eq!(a["q"], "un \"mot\"");
    }

    #[test]
    fn fichier_tronque_ou_vide() {
        assert_eq!(parse(""), Vdf::Map(vec![]));
        let v = parse("\"a\" { \"b\" \"1\" \"c\" {");
        assert_eq!(v.path(&["a", "b"]).and_then(Vdf::as_str), Some("1"));
        // Imbrication excessive : pas de débordement de pile.
        let deep = "\"k\" {".repeat(10_000);
        let _ = parse(&deep);
    }
}
