use super::*;
pub const LANGS: [&str; 5] = ["Rust", "Python", "JS", "JSON", "Plain"];
pub const TABLES: [&str; 3] = ["Banded", "Grid", "Plain"];
pub const CHARTS: [&str; 3] = ["Columns", "Line", "Bars"];
pub const UNITS: [&str; 5] = ["", "%", "$", "k", "M"];
pub fn format_metric(raw: &str, unit: &str) -> String {
    let t = raw.trim();
    if t.is_empty() {
        return String::new();
    }
    match unit {
        "$" => format!("${t}"),
        "" => t.to_string(),
        u => format!("{t}{u}"),
    }
}
pub fn series_palette(primary: u32, preset: usize) -> [u32; 4] {
    let mut out = vec![primary];
    let pal = PALETTES[preset.min(PALETTES.len() - 1)].1;
    let candidates = [
        pal[2], pal[3], pal[4], 0x397bf6, 0x22c55e, 0xf59e0b, 0xa855f7,
    ];
    for c in candidates {
        if out.len() >= 4 {
            break;
        }
        if !out.contains(&c) && c != pal[0] {
            out.push(c);
        }
    }
    while out.len() < 4 {
        out.push(primary);
    }
    [out[0], out[1], out[2], out[3]]
}
pub fn invalid_chart_cells(rows: &[Vec<String>]) -> std::collections::HashSet<(usize, usize)> {
    let mut bad = std::collections::HashSet::new();
    for (i, r) in rows.iter().enumerate().skip(1) {
        if r.iter().all(|v| v.trim().is_empty()) {
            continue;
        }
        for (j, v) in r.iter().enumerate().skip(1) {
            if number(v).is_none() {
                bad.insert((i, j));
            }
        }
    }
    bad
}
pub struct Draft {
    pub separator: usize,
    pub header: usize,
    pub node: Node,
    pub creating: bool,
    pub scroll: ScrollHandle,
    pub undo: Vec<GridState>,
    pub redo: Vec<GridState>,
    pub code_undo: Vec<(String, usize, u8)>,
    pub code_redo: Vec<(String, usize, u8)>,
    pub rows: Vec<Vec<String>>,
    pub source: String,
    pub code: bool,
    pub pos: (usize, usize),
    pub cursor: usize,
    pub all: bool,
    pub error: String,
}
#[derive(Clone, PartialEq)]
pub struct GridState {
    rows: Vec<Vec<String>>,
    pos: (usize, usize),
    color: u32,
    variant: u8,
    unit: String,
}
impl Kind {
    pub fn block(self) -> bool {
        matches!(self, Kind::Table | Kind::Code | Kind::Chart)
    }
}
impl Node {
    pub fn init_block(&mut self) {
        self.font = 22.;
        self.radius = 16.;
        self.text=match self.kind{
 Kind::Table=>"\t\t\n\t\t\n\t\t\n\t\t\n\t\t",
 Kind::Chart=>"Month\tVisitors\nJan\t32\nFeb\t56\nMar\t43\nApr\t71\nMay\t62\nJun\t92",
 _=>"fn main() {\n    let values = [3, 5, 8, 13];\n    let total: i32 = values.iter().sum();\n    println!(\"Total: {total}\");\n}"} .into();
        if self.kind == Kind::Code {
            self.color = 0x191b22
        }
    }
}
pub fn typed(k: &Keystroke, cx: &mut App) -> Option<String> {
    if k.modifiers.platform {
        return if k.key == "v" {
            cx.read_from_clipboard()
                .and_then(|v| v.text())
                .map(|v| v.replace("\r\n", "\n").replace('\r', "\n"))
        } else {
            None
        };
    }
    if k.modifiers.control {
        return None;
    }
    if k.key == "space" {
        return Some(" ".into());
    }
    k.key_char
        .clone()
        .or_else(|| (k.key.chars().count() == 1).then(|| k.key.clone()))
        .filter(|v| !v.contains(char::is_control))
}
#[cfg(test)]
fn parse(input: &str) -> Vec<Vec<String>> {
    read_cells(input, 0).unwrap()
}

// Tabs and newlines delimit the legacy on-disk grid. Reject embedded
// delimiters rather than silently shifting subsequent cells on reload.
fn read_cells(input: &str, mode: usize) -> Result<Vec<Vec<String>>, String> {
    let mut rows = Vec::new();
    let mut semicolon = false;
    let mut tab = false;
    let mut quoted = false;
    for ch in input.chars() {
        match ch {
            '"' => quoted = !quoted,
            ';' if !quoted => semicolon = true,
            '\t' if !quoted => tab = true,
            _ => {}
        }
    }
    let sep = match mode {
        1 => '\t',
        2 => ',',
        3 => ';',
        _ if tab => '\t',
        _ if semicolon => ';',
        _ if input
            .lines()
            .all(|v| v.trim().is_empty() || valid_number(v)) =>
        {
            '\t'
        }
        _ if input.lines().next().is_some_and(|s| !s.contains(','))
            && input
                .lines()
                .skip(1)
                .all(|s| s.trim().is_empty() || valid_number(s)) =>
        {
            '\t'
        }
        _ => ',',
    };
    for line in input.split('\n') {
        if rows.len() >= 64 {
            return Err("Paste up to 64 rows.".into());
        }
        let mut chars = line.chars().peekable();
        let mut row = Vec::new();
        let mut cell = String::new();
        let mut quote = false;
        let mut closed = false;
        while let Some(ch) = chars.next() {
            if quote {
                if ch == '"' {
                    if chars.peek() == Some(&'"') {
                        chars.next();
                        cell.push('"')
                    } else {
                        quote = false;
                        closed = true
                    }
                } else {
                    cell.push(ch)
                }
            } else if ch == sep {
                if row.len() >= 15 {
                    return Err("Paste up to 16 columns.".into());
                }
                row.push(std::mem::take(&mut cell));
                closed = false;
            } else if closed {
                return Err("Check quotes or paste delimiter.".into());
            } else if ch == '"' && cell.is_empty() {
                quote = true
            } else {
                cell.push(ch)
            }
        }
        if quote {
            return Err("Check quotes. Multiline cells are unsupported.".into());
        }
        row.push(cell);
        if row.iter().any(|v| v.contains('\t')) {
            return Err("Check tabs or paste delimiter.".into());
        }
        rows.push(row);
    }
    let width = rows.iter().map(Vec::len).max().unwrap_or(1);
    for row in &mut rows {
        row.resize(width, String::new());
    }
    Ok(rows)
}
pub fn stored_grid(input: &str) -> Vec<Vec<String>> {
    grid(input, '\t')
}
fn grid(input: &str, sep: char) -> Vec<Vec<String>> {
    let mut rows: Vec<Vec<_>> = input
        .split('\n')
        .map(|l| l.split(sep).map(str::to_string).collect())
        .collect();
    if rows.is_empty() {
        rows.push(vec![String::new()])
    }
    let width = rows.iter().map(|r| r.len()).max().unwrap_or(1);
    for r in &mut rows {
        r.resize(width, String::new())
    }
    rows
}
pub fn valid_number(s: &str) -> bool {
    number(s).is_some()
}
fn number(s: &str) -> Option<f32> {
    s.trim()
        .replace(',', ".")
        .parse::<f32>()
        .ok()
        .filter(|v| v.is_finite() && v.abs() < 1e15)
}
impl Draft {
    pub fn new(n: &Node) -> Self {
        let code = n.kind == Kind::Code;
        let rows = if code { vec![] } else { stored_grid(&n.text) };
        Self {
            node: n.clone(),
            separator: 0,
            header: 0,
            creating: false,
            scroll: ScrollHandle::new(),
            undo: vec![],
            redo: vec![],
            code_undo: vec![],
            code_redo: vec![],
            rows,
            source: n.text.clone(),
            code,
            pos: (0, 0),
            cursor: n.text.len(),
            all: !code,
            error: String::new(),
        }
    }
    pub fn snapshot(&self) -> GridState {
        GridState {
            rows: self.rows.clone(),
            pos: self.pos,
            color: self.node.color,
            variant: self.node.variant,
            unit: self.node.unit.clone(),
        }
    }
    pub fn change(&mut self, f: impl FnOnce(&mut Self)) {
        let prev = self.snapshot();
        self.error.clear();
        f(self);
        if self.rows != prev.rows
            || self.node.color != prev.color
            || self.node.variant != prev.variant
            || self.node.unit != prev.unit
        {
            if self.undo.len() >= 64 {
                self.undo.remove(0);
            }
            self.undo.push(prev);
            self.redo.clear();
        }
    }
    pub fn history(&mut self, redo: bool) {
        let now = self.snapshot();
        let (from, to) = if redo {
            (&mut self.redo, &mut self.undo)
        } else {
            (&mut self.undo, &mut self.redo)
        };
        if let Some(state) = from.pop() {
            to.push(now);
            self.rows = state.rows;
            self.node.color = state.color;
            self.node.variant = state.variant;
            self.node.unit = state.unit;
            self.select(state.pos.0, state.pos.1);
            self.error.clear();
        }
    }
    pub fn code_change(&mut self, action: impl FnOnce(&mut Self)) {
        let prev = (self.source.clone(), self.cursor, self.node.variant);
        action(self);
        if (self.source.clone(), self.cursor, self.node.variant) != prev && prev.0 != self.source {
            if self.code_undo.len() >= 100 {
                self.code_undo.remove(0);
            }
            self.code_undo.push(prev);
            self.code_redo.clear();
        }
    }
    pub fn code_history(&mut self, redo: bool) {
        let now = (self.source.clone(), self.cursor, self.node.variant);
        let (from, to) = if redo {
            (&mut self.code_redo, &mut self.code_undo)
        } else {
            (&mut self.code_undo, &mut self.code_redo)
        };
        if let Some((src, cur, var)) = from.pop() {
            to.push(now);
            self.source = src;
            self.cursor = cur.min(self.source.len());
            self.node.variant = var;
            self.all = false;
            self.error.clear();
        }
    }
    pub fn paste_at_cell(&mut self, input: &str) {
        let v = input.replace("\r\n", "\n").replace('\r', "\n");
        let text = v.trim_end_matches('\n');
        if text.is_empty() {
            self.error = "Copy cells first, then paste.".into();
            return;
        }
        let incoming = match read_cells(text, self.separator) {
            Ok(rows) => rows,
            Err(err) => {
                self.error = err;
                return;
            }
        };
        let (r0, c0) = self.pos;
        let need_rows = r0 + incoming.len();
        let need_cols = c0 + incoming[0].len();
        if need_rows > 64 || need_cols > 16 {
            self.error = "Pasted range exceeds table limit (64 × 16).".into();
            return;
        }
        let cur_cols = self.rows[0].len().max(need_cols);
        for row in &mut self.rows {
            row.resize(cur_cols, String::new());
        }
        while self.rows.len() < need_rows {
            self.rows.push(vec![String::new(); cur_cols]);
        }
        for (dr, r) in incoming.into_iter().enumerate() {
            for (dc, val) in r.into_iter().enumerate() {
                self.rows[r0 + dr][c0 + dc] = val;
            }
        }
        self.select(r0, c0);
    }
    pub fn paste(&mut self, input: &str) {
        let v = input.replace("\r\n", "\n").replace('\r', "\n");
        let text = v.trim_end_matches('\n');
        if text.is_empty() {
            self.error = "Copy cells first, then paste.".into();
            return;
        }
        if text.lines().count() > 64 {
            self.error = "Paste up to 64 rows.".into();
            return;
        }
        let mut rows = match read_cells(text, self.separator) {
            Ok(rows) => rows,
            Err(err) => {
                self.error = err;
                return;
            }
        };
        if rows[0].len() > 16 {
            self.error = "Paste up to 16 columns.".into();
            return;
        }
        if self.node.kind == Kind::Chart {
            if !(2..=5).contains(&rows[0].len()) {
                self.error = "Paste 2 to 5 columns (labels + 1–4 series).".into();
                return;
            }
            let first = &rows[0];
            let likely_header = first[0].trim().is_empty()
                || matches!(
                    first[0].trim().to_lowercase().as_str(),
                    "квартал"
                        | "месяц"
                        | "период"
                        | "год"
                        | "дата"
                        | "категория"
                        | "quarter"
                        | "month"
                        | "period"
                        | "year"
                        | "date"
                        | "category"
                        | "label"
                )
                || first[1..]
                    .iter()
                    .all(|v| matches!(v.trim().parse::<u16>(), Ok(1900..=2199)));
            if self.header == 2
                || (self.header == 0
                    && !likely_header
                    && first[1..].iter().all(|v| valid_number(v)))
            {
                let mut hdr = vec!["Label".into()];
                for s in 1..rows[0].len() {
                    hdr.push(if rows[0].len() == 2 {
                        "Value".into()
                    } else {
                        format!("Series {s}")
                    });
                }
                rows.insert(0, hdr);
            }
            if rows.len() > 64 {
                self.error = "Paste up to 63 values.".into();
                return;
            }
        }
        self.rows = rows;
        self.select(0, 0);
    }
    pub fn encoded(&self) -> String {
        self.rows
            .iter()
            .enumerate()
            .filter(|(i, r)| {
                self.node.kind != Kind::Chart || *i == 0 || r.iter().any(|v| !v.trim().is_empty())
            })
            .map(|(_, r)| r.join("\t"))
            .collect::<Vec<_>>()
            .join("\n")
    }
    pub fn result(&self, kind: Kind) -> Result<String, String> {
        if self.code {
            return Ok(self.source.clone());
        }
        if kind == Kind::Chart {
            if !(2..=5).contains(&self.rows[0].len())
                || self
                    .rows
                    .iter()
                    .skip(1)
                    .all(|r| r.iter().all(|v| v.trim().is_empty()))
            {
                return Err("Use 2–5 columns and at least one data row.".into());
            }
            for (i, r) in self.rows.iter().enumerate().skip(1) {
                if r.iter().all(|v| v.trim().is_empty()) {
                    continue;
                }
                for (j, cell) in r.iter().enumerate().skip(1) {
                    if number(cell).is_none() {
                        return Err(if self.rows[0].len() == 2 {
                            format!("Row {} needs a numeric value.", i + 1)
                        } else {
                            format!("Row {}, Col {} needs a numeric value.", i + 1, j + 1)
                        });
                    }
                }
            }
        }
        Ok(self.encoded())
    }
    pub fn select(&mut self, r: usize, c: usize) {
        self.pos = (r, c);
        self.all = true;
        self.scroll.scroll_to_item(r);
        let viewport = f32::from(self.scroll.bounds().size.width);
        if viewport > 0. {
            let cw = ((viewport - 34.) / self.rows[0].len() as f32).max(86.);
            let mut off = self.scroll.offset();
            let x = f32::from(off.x);
            let start = if c == 0 { 0. } else { 32. + c as f32 * cw };
            let end = 32. + (c + 1) as f32 * cw;
            if start + x < 0. {
                off.x = px(-start)
            } else if end + x > viewport {
                off.x = px(viewport - end)
            }
            self.scroll.set_offset(off);
        }
        self.cursor = self.rows[r][c].len()
    }
    pub fn grid_action(&mut self, i: usize, chart: bool) {
        let (r, c) = self.pos;
        let cols = self.rows[0].len();
        match i {
            0 if self.rows.len() < 64 => {
                self.rows.insert(r + 1, vec![String::new(); cols]);
                self.select(r + 1, c)
            }
            1 if self.rows.len() > if chart { 2 } else { 1 } => {
                let r = if chart { r.max(1) } else { r };
                self.rows.remove(r);
                self.select(r.min(self.rows.len() - 1), c)
            }
            2 if cols < if chart { 5 } else { 16 } => {
                for row in &mut self.rows {
                    row.insert(c + 1, String::new())
                }
                self.select(r, c + 1)
            }
            3 if cols > if chart { 2 } else { 1 } => {
                let c = if chart { c.max(1) } else { c };
                for row in &mut self.rows {
                    row.remove(c);
                }
                self.select(r, c.min(cols - 2))
            }
            _ => {}
        }
    }
}
impl Editor {
    pub fn edit_block(&mut self) {
        if let Some(n) = self.s.selected()
            && n.kind.block()
        {
            self.ui.draft = Some(Draft::new(n))
        }
    }
    pub fn create_data(&mut self, kind: Kind) {
        let [_, _, w, h] = self.s.slide().content();
        let scale = (w / 720.).min(h / 404.).min(1.);
        let (b, t) = (720. * scale, 404. * scale);
        let mut n = Node::new(
            kind,
            [(w - b) / 2., (h - t) / 2., b, t],
            PALETTES[self.s.doc.preset].1[2],
        );
        n.init_block();
        let mut draft = Draft::new(&n);
        draft.creating = true;
        draft.all = true;
        self.ui.draft = Some(draft);
    }
    pub fn apply_draft(&mut self) {
        let Some(d) = self.ui.draft.as_mut() else {
            return;
        };
        match d.result(d.node.kind) {
            Err(e) => {
                d.error = e;
                return;
            }
            Ok(text) => d.node.text = text,
        }
        let d = self.ui.draft.take().unwrap();
        if d.creating {
            self.ui.tool = Some(d.node.kind);
            self.ui.hand = false;
            self.ui.pending = Some(d);
            return;
        }
        let mut n = d.node;
        if n.highlight > n.text.lines().count() {
            n.highlight = 0;
        }
        let old = self.s.clone();
        if let Some(prev) = self.s.node()
            && prev.id == n.id
        {
            prev.text = n.text;
            prev.highlight = n.highlight;
            prev.color = n.color;
            prev.variant = n.variant;
            prev.unit = n.unit;
        }
        if old.doc != self.s.doc {
            self.record(old)
        }
    }
    pub fn draft_key(&mut self, k: &Keystroke, cx: &mut Cx) {
        cx.notify();
        let key = k.key.as_str();
        let m = k.modifiers;
        if key == "escape" {
            self.ui.draft = None;
            return;
        }
        if key == "enter" && m.platform {
            self.apply_draft();
            return;
        }
        let d = self.ui.draft.as_mut().unwrap();
        if m.platform && key == "z" {
            if d.code {
                d.code_history(m.shift);
            } else {
                d.history(m.shift);
            }
            return;
        }
        if d.code {
            d.code_change(|v| v.edit_key(k, cx));
        } else {
            d.change(|v| v.edit_key(k, cx));
        }
    }
}
impl Draft {
    fn edit_key(&mut self, k: &Keystroke, cx: &mut Cx) {
        let d = self;
        let key = k.key.as_str();
        let m = k.modifiers;
        d.error.clear();
        if m.platform && key == "a" {
            d.all = true;
            return;
        }
        if !d.code {
            let (r, c) = d.pos;
            let cols = d.rows[0].len();
            let h = d.rows.len();
            match key {
                "left" if d.all && c > 0 => {
                    d.select(r, c - 1);
                    return;
                }
                "right" if d.all && c + 1 < cols => {
                    d.select(r, c + 1);
                    return;
                }
                "up" => {
                    d.select(r.saturating_sub(1), c);
                    return;
                }
                "down" | "enter" => {
                    d.select((r + 1).min(h - 1), c);
                    return;
                }
                "tab" => {
                    let idx = (r * cols + c + if m.shift { h * cols - 1 } else { 1 }) % (h * cols);
                    d.select(idx / cols, idx % cols);
                    return;
                }
                "v" if m.platform => {
                    if let Some(v) = typed(k, cx)
                        && (v.contains('\n') || v.contains('\t'))
                    {
                        if d.node.kind == Kind::Table {
                            d.paste_at_cell(&v);
                        } else {
                            d.paste(&v);
                        }
                        return;
                    }
                }
                _ => {}
            }
        }
        let s = if d.code {
            &mut d.source
        } else {
            &mut d.rows[d.pos.0][d.pos.1]
        };
        d.cursor = d.cursor.min(s.len());
        let prev = s[..d.cursor].char_indices().last().map_or(0, |(i, _)| i);
        let next = s[d.cursor..]
            .chars()
            .next()
            .map_or(s.len(), |c| d.cursor + c.len_utf8());
        match key {
            "c" if m.platform => {
                cx.write_to_clipboard(ClipboardItem::new_string(s.clone()));
                return;
            }
            "left" => d.cursor = prev,
            "right" => d.cursor = next,
            "home" => d.cursor = 0,
            "end" => d.cursor = s.len(),
            "up" | "down" if d.code => {
                let start = s[..d.cursor].rfind('\n').map_or(0, |i| i + 1);
                let col = s[start..d.cursor].chars().count();
                let dest = if key == "up" {
                    s[..start.saturating_sub(1)]
                        .rfind('\n')
                        .map_or(0, |i| i + 1)
                } else {
                    s[d.cursor..].find('\n').map_or(start, |i| d.cursor + i + 1)
                };
                d.cursor = dest
                    + s[dest..]
                        .split('\n')
                        .next()
                        .unwrap()
                        .chars()
                        .take(col)
                        .map(char::len_utf8)
                        .sum::<usize>()
            }
            "backspace" | "delete" => {
                if d.all {
                    s.clear();
                    d.cursor = 0
                } else if key == "backspace" {
                    s.replace_range(prev..d.cursor, "");
                    d.cursor = prev
                } else {
                    s.replace_range(d.cursor..next, "")
                }
            }
            _ => {
                let Some(v) = (match key {
                    "tab" => Some("    ".into()),
                    "enter" => Some("\n".into()),
                    _ => typed(k, cx),
                }) else {
                    return;
                };
                if d.all {
                    s.clear();
                    d.cursor = 0
                }
                s.insert_str(d.cursor, &v);
                d.cursor += v.len()
            }
        }
        d.all = false
    }
}
// Compatible series keep their category positions throughout Smart Animate.
pub fn interpolate_series(from: &str, to: &str, t: f32) -> Option<(String, ChartFrame)> {
    let a = stored_grid(from);
    let mut b = stored_grid(to);
    if a.len() != b.len() || a[0] != b[0] || b[0].len() != 2 {
        return None;
    }
    let scale = |rows: &[Vec<String>]| {
        let (mut lo, mut hi) = (0f32, 0f32);
        for row in rows.iter().skip(1) {
            let v = numeric(&row[1]);
            lo = lo.min(v);
            hi = hi.max(v)
        }
        move |v: f32| (v - lo) / (hi - lo).max(0.00001)
    };
    let (left, right) = (scale(&a), scale(&b));
    let lerp = |x: f32, y: f32| x + (y - x) * t;
    let mut frame = ChartFrame {
        line: 0.,
        zero: lerp(left(0.), right(0.)),
        positions: vec![],
    };
    for (before, after) in a.iter().zip(&mut b).skip(1) {
        if before[0] != after[0] {
            return None;
        }
        let (x, y) = (number(&before[1])?, number(&after[1])?);
        frame.positions.push(lerp(left(x), right(y)));
        let value = lerp(x, y);
        if t <= 0. {
            after[1] = before[1].clone()
        } else if t < 1. && x != y {
            after[1] = if x.fract() == 0. && y.fract() == 0. {
                format!("{value:.0}")
            } else {
                format!("{value:.2}")
            };
        }
    }
    Some((
        b.iter()
            .map(|r| r.join("\t"))
            .collect::<Vec<_>>()
            .join("\n"),
        frame,
    ))
}
pub fn numeric(s: &str) -> f32 {
    number(s).unwrap_or_default()
}
#[cfg(test)]
mod tests {
    use super::model::*;
    #[test]
    fn grid_and_data() {
        let mut n = Node::new(Kind::Chart, [0.; 4], RED);
        n.init_block();
        let mut d = super::Draft::new(&n);
        assert_eq!(d.result(n.kind).unwrap(), n.text);
        d.rows[1][1] = "bad".into();
        assert!(d.result(n.kind).is_err());
        d.rows = super::parse("Day;Count\nTue;2,5");
        assert!(d.result(n.kind).is_ok());
        assert_eq!(super::numeric("2,5"), 2.5);
        d.grid_action(0, true);
        assert_eq!(d.rows.len(), 3);
        assert_eq!(super::stored_grid("1,620\n")[0], ["1,620"]);
        assert_eq!(super::stored_grid("1,620\n").len(), 2)
    }
    #[test]
    fn paste_chart_history_and_validation() {
        let mut n = Node::new(Kind::Chart, [0.; 4], RED);
        n.init_block();
        let mut d = super::Draft::new(&n);
        d.change(|v| v.paste("Янв\t2,5\r\nФев\t-4\r\n"));
        assert_eq!(d.encoded(), "Label\tValue\nЯнв\t2,5\nФев\t-4");
        assert!(d.result(Kind::Chart).is_ok());
        d.history(false);
        assert_eq!(d.encoded(), n.text);
        d.history(true);
        assert_eq!(d.rows[1][1], "2,5");
        let before = d.encoded();
        d.change(|v| v.paste("a\tb\tc\td\te\tf"));
        assert!(!d.error.is_empty());
        assert_eq!(d.encoded(), before);
        d.change(|v| v.grid_action(0, true));
        assert_eq!(d.encoded(), before);
        d.rows[1][0] = "Missing value".into();
        assert!(d.result(Kind::Chart).is_err());
    }
    #[test]
    fn chart_positions_morph_continuously() {
        let a = "Day\tCount\nMon\t0\nTue\t1";
        let b = "Day\tCount\nMon\t1\nTue\t1";
        let (_, f) = super::interpolate_series(a, b, 0.25).unwrap();
        assert_eq!(f.positions, [0.25, 1.]);
        assert!(super::interpolate_series(a, &b.replace("Mon", "Sun"), 0.5).is_none());
        let signed = "Day\tCount\nMon\t-1\nTue\t1";
        assert_eq!(
            super::interpolate_series(a, signed, 0.5).unwrap().1.zero,
            0.25
        );
    }
    #[test]
    fn blank_table_keeps_dimensions_when_reopened() {
        let mut n = Node::new(Kind::Table, [0.; 4], RED);
        n.init_block();
        let d = super::Draft::new(&n);
        assert!(d.rows.iter().flatten().all(String::is_empty));
        assert_eq!((d.rows.len(), d.rows[0].len()), (5, 3));
        assert_eq!(d.result(n.kind).unwrap(), n.text);
    }
    #[test]
    fn table_insert_column_is_reversible() {
        let mut n = Node::new(Kind::Table, [0.; 4], RED);
        n.init_block();
        let mut d = super::Draft::new(&n);
        d.select(1, 1);
        d.change(|v| v.grid_action(2, false));
        assert_eq!(d.pos, (1, 2));
        assert_eq!(d.rows[1][2], "");
        d.history(false);
        assert_eq!(d.pos, (1, 1));
        assert_eq!(d.encoded(), n.text);
    }
    #[test]
    fn code_draft_supports_undo_and_redo() {
        let mut n = Node::new(Kind::Code, [0.; 4], 0x191b22);
        n.init_block();
        let orig = n.text.clone();
        let mut d = super::Draft::new(&n);
        d.code_change(|v| {
            v.source = "println!(\"new\");".into();
            v.cursor = v.source.len();
        });
        assert_ne!(d.source, orig);
        d.code_history(false);
        assert_eq!(d.source, orig);
        d.code_history(true);
        assert_eq!(d.source, "println!(\"new\");");
    }
    #[test]
    fn table_paste_at_cell_preserves_surrounding_cells() {
        let mut n = Node::new(Kind::Table, [0.; 4], RED);
        n.text = "A\tB\tC\nD\tE\tF\nG\tH\tI".into();
        let mut d = super::Draft::new(&n);
        d.select(1, 1);
        d.change(|v| v.paste_at_cell("1\t2\n3\t4"));
        assert_eq!(d.rows[0], vec!["A", "B", "C"]);
        assert_eq!(d.rows[1], vec!["D", "1", "2"]);
        assert_eq!(d.rows[2], vec!["G", "3", "4"]);
        d.history(false);
        assert_eq!(d.encoded(), n.text);
    }
    #[test]
    fn multi_series_chart_validation_units_and_error_cells() {
        let mut n = Node::new(Kind::Chart, [0.; 4], RED);
        n.init_block();
        let mut d = super::Draft::new(&n);
        d.change(|v| v.paste("Month\tPlan\tActual\nJan\t10\t12\nFeb\t20\tbad"));
        assert_eq!(d.rows[0].len(), 3);
        let bad = super::invalid_chart_cells(&d.rows);
        assert!(bad.contains(&(2, 2)));
        assert_eq!(bad.len(), 1);
        assert!(d.result(Kind::Chart).is_err());

        d.rows[2][2] = "24".into();
        assert!(d.result(Kind::Chart).is_ok());

        // Add/remove series within 2..=5 bounds
        d.grid_action(2, true);
        assert_eq!(d.rows[0].len(), 4);
        d.grid_action(3, true);
        assert_eq!(d.rows[0].len(), 3);
        d.grid_action(3, true);
        assert_eq!(d.rows[0].len(), 2);
        d.grid_action(3, true);
        assert_eq!(d.rows[0].len(), 2); // cannot shrink below 2

        assert_eq!(super::format_metric("42", "$"), "$42");
        assert_eq!(super::format_metric("18", "%"), "18%");
        assert_eq!(super::format_metric("3.5", "k"), "3.5k");
        assert_eq!(super::format_metric("12", ""), "12");
        let pal = super::series_palette(RED, 0);
        assert_eq!(pal[0], RED);
        assert_ne!(pal[1], RED);
    }
}

#[cfg(test)]
mod paste_regression {
    use super::*;
    #[::core::prelude::v1::test]
    fn years_and_decimals() {
        let mut d = Draft::new(&Node::new(Kind::Chart, [0.; 4], 0));
        d.paste("Квартал\t2024\t2025\nQ1\t10\t20\nQ2\t20\t40");
        assert_eq!(d.rows.len(), 3);
        assert_eq!(d.rows[0][2], "2025");
        assert_eq!(read_cells("Доля\n12,5\n23,7", 0).unwrap()[2], ["23,7"]);
        assert!(suspect_header(
            "Label\tSeries 1\tSeries 2\nКвартал\t2024\t2025\nQ1\t10\t20"
        ));
        d.header = 2;
        d.paste("X\t2024\t2025\nY\t10\t20");
        assert_eq!(d.rows.len(), 3);
        assert_eq!(read_cells("12,5\n23,7", 0).unwrap()[1], ["23,7"]);
        assert_eq!(read_cells("12,5\n23,7", 2).unwrap()[1], ["23", "7"]);
        assert_eq!(
            read_cells("Регион,Выручка\n\"Москва, центр\",500", 0).unwrap()[1],
            ["Москва, центр", "500"]
        );
        assert_eq!(
            read_cells("\"a\"\"b\",x,", 2).unwrap()[0],
            ["a\"b", "x", ""]
        );
        assert!(read_cells("\"a\nb\",x", 0).is_err());
    }
}

pub struct TableLayout {
    pub cells: Vec<Vec<Vec<String>>>,
    pub overflow: Option<String>,
}
pub fn table_layout(n: &Node) -> std::rc::Rc<TableLayout> {
    type Cache = std::collections::VecDeque<((String, u32, u32, u32), std::rc::Rc<TableLayout>)>;
    thread_local! {static CACHE:std::cell::RefCell<Cache>=Default::default();}
    let [_, _, w, h] = n.rect;
    let key = (n.text.clone(), w.to_bits(), h.to_bits(), n.font.to_bits());
    CACHE.with(|cache| {
        let mut cache = cache.borrow_mut();
        if let Some((_, v)) = cache.iter().find(|(k, _)| *k == key) {
            return v.clone();
        }
        let rows = stored_grid(&n.text);
        let cw = w / rows[0].len() as f32;
        let rh = h / rows.len() as f32;
        let font = n.font.min(rh * 0.56).min(cw * 0.18);
        let limit = ((rh / (font * 1.2)).floor() as usize).clamp(1, 128);
        let mut overflow = None;
        let cells = rows
            .iter()
            .enumerate()
            .map(|(i, row)| {
                row.iter()
                    .enumerate()
                    .map(|(j, cell)| {
                        #[cfg(target_os = "macos")]
                        let (lines, too_long) = crate::export::mac_pdf::cell_lines(
                            cell,
                            font,
                            i == 0,
                            (cw - font * 1.3 - 1.).max(1.),
                            limit,
                        );
                        #[cfg(not(target_os = "macos"))]
                        let (lines, too_long) = (
                            vec![cell.clone()],
                            cell.chars().count() as f32 * font * 0.6 > cw - font * 1.3,
                        );
                        if too_long && overflow.is_none() {
                            overflow =
                                Some(format!("{}{}", (b'A' + j.min(25) as u8) as char, i + 1));
                        }
                        lines
                    })
                    .collect()
            })
            .collect();
        let result = std::rc::Rc::new(TableLayout { cells, overflow });
        if cache.len() >= 16 {
            cache.pop_back();
        }
        if key.0.len() < 131072 {
            cache.push_front((key, result.clone()));
        }
        result
    })
}

pub fn tick(lo: f32, hi: f32, j: usize, unit: &str) -> String {
    let value = match j {
        0 => hi,
        2 => lo,
        _ => lo + (hi - lo) * 0.5,
    };
    let label = if value == 0. {
        "0".into()
    } else if value.abs() >= 1e6 || value.abs() < 0.001 {
        format!("{value:.2e}")
    } else {
        format!("{value:.4}")
            .trim_end_matches('0')
            .trim_end_matches('.')
            .to_string()
    };
    format_metric(&label, unit)
}
pub fn fit_label(text: &str, size: f32, space: f32) -> f32 {
    let weight = text
        .chars()
        .map(|c| {
            if c.is_ascii_digit() {
                0.58
            } else if c.is_ascii() {
                0.78
            } else {
                1.
            }
        })
        .sum::<f32>()
        .max(1.);
    size.min(space.max(0.1) / weight)
}

pub fn label_ink(color: u32) -> u32 {
    let scale = if ((color >> 16) & 255) * 3 + ((color >> 8) & 255) * 6 + (color & 255) > 1280 {
        0.52
    } else {
        0.85
    };
    let channel = |v: u32| ((v & 255) as f32 * scale) as u32;
    channel(color >> 16) << 16 | channel(color >> 8) << 8 | channel(color)
}

pub fn suspect_header(text: &str) -> bool {
    let rows = stored_grid(text);
    rows.len() >= 3
        && rows[0].len() > 1
        && rows[0][0] == "Label"
        && rows[0][1].starts_with("Series ")
        && rows[1][1..]
            .iter()
            .all(|n| matches!(n.trim().parse::<u16>(), Ok(1900..=2199)))
}
