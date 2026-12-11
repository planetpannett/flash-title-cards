//! Title splitting, ported from TitleCardMaker's Title class: splits an episode title over
//! several lines the same way TitleCardMaker does.

const SPLIT_CHARACTERS: [char; 10] = [':', ',', ')', ']', '?', '!', '-', '.', '/', '|'];

fn len(s: &str) -> usize {
    s.chars().count()
}

/// Character-indexed slice (Python's s[a:b])
fn slice(s: &str, a: usize, b: usize) -> String {
    s.chars().skip(a).take(b.saturating_sub(a)).collect()
}

fn py_strip(s: &str) -> String {
    s.trim().to_string()
}

pub fn evenly_split(title: &str) -> String {
    let mut l0: Vec<String> = Vec::new();
    let mut l1: Vec<String> = Vec::new();
    let sum = |v: &Vec<String>| v.iter().map(|w| len(w)).sum::<usize>();
    for word in title.split_whitespace() {
        l1.push(word.to_string());
        while !l1.is_empty() && sum(&l0) < sum(&l1) && (sum(&l1) as i64 - sum(&l0) as i64).unsigned_abs() as usize >= 2 * len(&l1[0]) {
            let w = l1.remove(0);
            l0.push(w);
        }
    }
    if l0.is_empty() {
        return l1.join(" ");
    }
    format!("{}\n{}", l0.join(" "), l1.join(" "))
}

fn top_split(title: &str, max_w: usize, max_c: usize) -> String {
    let mut all: Vec<String> = vec![title.to_string()];
    for _ in 0..(max_c + 2 - 1) {
        let mut top = all.pop().unwrap_or_default();
        let mut bottom = String::new();
        while (len(&top) > max_w || (1..6).contains(&len(&bottom))) && top.contains(' ') {
            let mut special = false;
            for c in SPLIT_CHARACTERS {
                let pat = format!("{c} ");
                if slice(&top, max_w / 2, max_w).contains(&pat) {
                    let (t, add) = top.rsplit_once(&pat).map(|(a, b)| (a.to_string(), b.to_string())).unwrap();
                    top = format!("{t}{c}");
                    bottom = format!("{add} {bottom}");
                    special = true;
                    break;
                }
            }
            if !special {
                match top.rsplit_once(' ') {
                    Some((t, add)) => {
                        let (t, add) = (t.to_string(), add.to_string());
                        top = t;
                        bottom = py_strip(&format!("{add} {bottom}"));
                    }
                    None => break,
                }
            }
        }
        all.push(top);
        all.push(bottom);
    }
    let mut all: Vec<String> = all.iter().map(|s| py_strip(s)).filter(|s| !s.is_empty()).collect();
    if all.len() > max_c {
        let n = all.len();
        all[n - 2] = format!("{} {}", all[n - 2], all[n - 1]);
        all.pop();
    }
    all.join("\n")
}

fn bottom_split(title: &str, max_w: usize, max_c: usize) -> String {
    let mut all: Vec<String> = vec![title.to_string()];
    for _ in 0..(max_c + 2 - 1) {
        let mut top = String::new();
        let mut bottom = all.pop().unwrap_or_default();
        while bottom.contains(' ') && (len(&bottom) > max_w || (1..6).contains(&len(&top))) {
            let mut special = false;
            for c in SPLIT_CHARACTERS {
                let pat = format!("{c} ");
                if slice(&bottom, 0, max_w.min(len(&bottom) / 2)).contains(&pat) {
                    let (add, b) = bottom.split_once(&pat).map(|(a, b)| (a.to_string(), b.to_string())).unwrap();
                    bottom = b;
                    top = format!("{top} {add}{c}");
                    special = true;
                    break;
                }
            }
            if !special {
                let (add, b) = bottom.split_once(' ').map(|(a, b)| (a.to_string(), b.to_string())).unwrap();
                bottom = b;
                top = py_strip(&format!("{top} {add}"));
            }
        }
        all.push(bottom);
        all.push(top);
    }
    let mut all: Vec<String> = all.iter().rev().map(|s| py_strip(s)).filter(|s| !s.is_empty()).collect();
    if all.len() > max_c {
        let n = all.len();
        all[n - 2] = format!("{} {}", all[n - 2], all[n - 1]);
        all.pop();
    }
    all.join("\n")
}

/// split_style: "top", "bottom", "even" or "forced even"
pub fn split(title: &str, max_line_width: usize, max_line_count: usize, split_style: &str) -> String {
    if !title.contains(' ') {
        return title.to_string();
    }
    if split_style == "forced even" {
        return evenly_split(title);
    }
    if max_line_count <= 1 || len(title) <= max_line_width {
        return title.to_string();
    }
    match split_style {
        "even" => evenly_split(title),
        "top" => top_split(title, max_line_width, max_line_count),
        "bottom" => bottom_split(title, max_line_width, max_line_count),
        _ => title.to_string(),
    }
}

/// Split text into `num_lines` lines as evenly as possible (TitleCardMaker's split_into_lines).
pub fn split_into_lines(text: &str, num_lines: usize) -> Vec<String> {
    let words: Vec<&str> = text.split_whitespace().collect();
    let n = words.len();
    if n == 0 {
        return vec![String::new(); num_lines];
    }
    if num_lines >= n {
        let mut v: Vec<String> = words.iter().map(|w| w.to_string()).collect();
        v.extend(std::iter::repeat(String::new()).take(num_lines - n));
        return v;
    }
    let mut prefix = vec![0usize; n + 1];
    for i in 0..n {
        prefix[i + 1] = prefix[i] + len(words[i]);
    }
    let cost = |i: usize, j: usize| -> f64 {
        if i >= j {
            return 0.0;
        }
        let spaces = (j - i).saturating_sub(1);
        (prefix[j] - prefix[i] + spaces) as f64
    };
    let k_max = num_lines;
    let mut dp = vec![vec![f64::INFINITY; n + 1]; k_max + 1];
    let mut back = vec![vec![0usize; n + 1]; k_max + 1];
    for i in 1..=n {
        dp[1][i] = cost(0, i);
        back[1][i] = 0;
    }
    for k in 2..=k_max {
        for i in 1..=n {
            let mut best = f64::INFINITY;
            let mut best_j = 0;
            for j in (k - 1)..i {
                let val = dp[k - 1][j].max(cost(j, i));
                if val < best {
                    best = val;
                    best_j = j;
                }
            }
            dp[k][i] = best;
            back[k][i] = best_j;
        }
    }
    let mut parts = Vec::new();
    let (mut k, mut i) = (k_max, n);
    while k > 0 {
        let j = back[k][i];
        parts.push((j, i));
        i = j;
        k -= 1;
    }
    parts.reverse();
    let mut lines: Vec<String> =
        parts.iter().map(|&(a, b)| if a >= b { String::new() } else { words[a..b].join(" ") }).collect();
    if lines.len() < num_lines {
        lines.extend(std::iter::repeat(String::new()).take(num_lines - lines.len()));
    } else if lines.len() > num_lines {
        let merged = lines[num_lines - 1..].iter().filter(|l| !l.is_empty()).cloned().collect::<Vec<_>>().join(" ");
        lines.truncate(num_lines - 1);
        lines.push(merged);
    }
    lines
}

#[cfg(test)]
mod tests {
    use super::*;
    #[test]
    fn splits_like_titlecardmaker() {
        let t = "The One Where Rachel's Sister Babysits";
        assert_eq!(split(t, 25, 2, "bottom"), "The One Where\nRachel's Sister Babysits");
        assert_eq!(split(t, 25, 2, "top"), "The One Where Rachel's\nSister Babysits");
    }
}
