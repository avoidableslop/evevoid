// An excerpt of oxcyde's shell/src/plugins.rs, copied verbatim (MIT): the struct at lines 20-26 and the function at lines 165-176.
#[derive(Clone, Debug, Default, PartialEq)]
pub struct Plug {
    pub text: String,
    pub icon: String,
    pub color: String,
    pub click: String,
}


pub fn parse(line: &str) -> (Plug, Option<u64>) {
    let line = line.trim();
    if let Ok(v) = serde_json::from_str::<serde_json::Value>(line) {
        if v.is_object() {
            let s = |k: &str| v.get(k).and_then(|x| x.as_str()).unwrap_or("").to_string();
            // a widget gets several lines; the bar takes the first (bar.rs)
            let text: String = s("text").chars().take(400).collect();
            return (Plug { text, icon: s("icon"), color: s("color"), click: s("click") }, v.get("interval").and_then(|x| x.as_u64()));
        }
    }
    (Plug { text: line.chars().take(48).collect(), ..Default::default() }, None)
}
