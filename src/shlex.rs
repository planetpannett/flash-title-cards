//! Python's `shlex.split()` (POSIX mode), which TitleCardMaker uses to turn its command strings
//! into program arguments. Using the same splitter keeps the arguments identical.

pub fn split(s: &str) -> Result<Vec<String>, String> {
    #[derive(PartialEq, Clone, Copy)]
    enum St {
        Ws,
        Word,
        Quote(char),
        Esc(char), // the state to return to: 'a' = word, '"' = in double quotes
    }
    let mut out = Vec::new();
    let mut tok = String::new();
    let mut quoted = false;
    let mut st = St::Ws;
    for c in s.chars() {
        match st {
            St::Ws => {
                if c.is_whitespace() {
                    continue;
                } else if c == '\\' {
                    st = St::Esc('a');
                } else if c == '\'' || c == '"' {
                    quoted = true;
                    st = St::Quote(c);
                } else {
                    tok.push(c);
                    st = St::Word;
                }
            }
            St::Word => {
                if c.is_whitespace() {
                    out.push(std::mem::take(&mut tok));
                    quoted = false;
                    st = St::Ws;
                } else if c == '\'' || c == '"' {
                    quoted = true;
                    st = St::Quote(c);
                } else if c == '\\' {
                    st = St::Esc('a');
                } else {
                    tok.push(c);
                }
            }
            St::Quote(q) => {
                if c == q {
                    st = St::Word;
                } else if q == '"' && c == '\\' {
                    st = St::Esc('"');
                } else {
                    tok.push(c);
                }
            }
            St::Esc(back) => {
                if back == '"' && c != '"' && c != '\\' {
                    tok.push('\\');
                }
                tok.push(c);
                st = if back == '"' { St::Quote('"') } else { St::Word };
            }
        }
    }
    match st {
        St::Quote(_) => return Err("No closing quotation".into()),
        St::Esc(_) => return Err("No escaped character".into()),
        _ => {}
    }
    if !tok.is_empty() || quoted {
        out.push(tok);
    }
    Ok(out)
}

#[cfg(test)]
mod tests {
    #[test]
    fn like_python() {
        let s = r#"convert "a b" -font "C:\x\y.ttf" label:"he\"llo \%x" \( x \) 'q' 2>&1"#;
        assert_eq!(
            super::split(s).unwrap(),
            vec!["convert", "a b", "-font", r"C:\x\y.ttf", r#"label:he"llo \%x"#, "(", "x", ")", "q", "2>&1"]
        );
        assert_eq!(super::split(r"a\ b").unwrap(), vec!["a b"]);
        assert_eq!(super::split(r#"x "" y"#).unwrap(), vec!["x", "", "y"]);
    }
}
