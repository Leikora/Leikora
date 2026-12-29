use std::collections::BTreeMap;

#[derive(Debug, Clone, PartialEq)]
pub enum Vdf {
    Str(String),
    Map(BTreeMap<String, Vdf>),
}

impl Vdf {
    pub fn get(&self, key: &str) -> Option<&Vdf> {
        match self {
            Vdf::Map(m) => m.get(&key.to_lowercase()),
            _ => None,
        }
    }
    pub fn str(&self, key: &str) -> Option<&str> {
        match self.get(key) {
            Some(Vdf::Str(s)) => Some(s),
            _ => None,
        }
    }
    pub fn values(&self) -> Vec<&Vdf> {
        match self {
            Vdf::Map(m) => m.values().collect(),
            _ => vec![],
        }
    }
}

enum Tok {
    Str(String),
    Open,
    Close,
}

fn tokens(s: &str) -> Vec<Tok> {
    let mut out = vec![];
    let mut it = s.chars().peekable();
    while let Some(c) = it.next() {
        match c {
            '{' => out.push(Tok::Open),
            '}' => out.push(Tok::Close),
            '/' if it.peek() == Some(&'/') => {
                for c in it.by_ref() {
                    if c == '\n' {
                        break;
                    }
                }
            }
            '"' => {
                let mut b = String::new();
                while let Some(c) = it.next() {
                    match c {
                        '"' => break,
                        '\\' => match it.next() {
                            Some('n') => b.push('\n'),
                            Some('t') => b.push('\t'),
                            Some(x) => b.push(x),
                            None => {}
                        },
                        x => b.push(x),
                    }
                }
                out.push(Tok::Str(b));
            }
            _ => {}
        }
    }
    out
}

pub fn parse(s: &str) -> Vdf {
    fn map(t: &mut std::vec::IntoIter<Tok>, depth: usize) -> Vdf {
        let mut m = BTreeMap::new();
        let mut key: Option<String> = None;
        while let Some(tok) = t.next() {
            match tok {
                Tok::Str(s) => match key.take() {
                    None => key = Some(s),
                    Some(k) => {
                        m.insert(k.to_lowercase(), Vdf::Str(s));
                    }
                },
                Tok::Open => {
                    if depth > 64 {
                        break;
                    }
                    let v = map(t, depth + 1);
                    if let Some(k) = key.take() {
                        m.insert(k.to_lowercase(), v);
                    }
                }
                Tok::Close => break,
            }
        }
        Vdf::Map(m)
    }
    map(&mut tokens(s).into_iter(), 0)
}
