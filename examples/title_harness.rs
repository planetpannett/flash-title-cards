//! Prints split titles for comparing with TitleCardMaker (tests/title_check.py).
fn main() {
    let input = std::fs::read_to_string(std::env::args().nth(1).unwrap()).unwrap();
    let cases: Vec<serde_json::Value> = serde_json::from_str(&input).unwrap();
    let out: Vec<String> = cases
        .iter()
        .map(|c| {
            let t = c[0].as_str().unwrap();
            let (w, n, s) = (c[1].as_u64().unwrap() as usize, c[2].as_u64().unwrap() as usize, c[3].as_str().unwrap());
            if s == "lines" {
                ftc::title::split_into_lines(t, n).join("|")
            } else {
                ftc::title::split(t, w, n, s)
            }
        })
        .collect();
    println!("{}", serde_json::to_string(&out).unwrap());
}
