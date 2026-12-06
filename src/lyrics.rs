//! Local timed lyrics. Always use the audio clock (including paused/seeked playback).
use std::{path::{Path, PathBuf}, sync::mpsc, fs, thread};
#[derive(Clone, Debug, PartialEq)]
pub struct Line { pub time: f32, pub text: String }
pub fn parse(text: &str) -> Result<Vec<Line>, String> {
    let mut lines = Vec::new();
    let mut offset = 0f32;
    for raw in text.trim_start_matches('\u{feff}').lines() {
        if let Some(value) = raw.trim().strip_prefix("[offset:").and_then(|s|s.strip_suffix(']')) {
            offset = value.parse::<f32>().ok().filter(|n|n.is_finite()).unwrap_or(0.) / 1000.;
        }
        let mut rest = raw.trim();
        let mut times = Vec::new();
        while let Some(tagged) = rest.strip_prefix('[') {
            let Some((tag, tail)) = tagged.split_once(']') else { break; };
            if let Some((m,s)) = tag.split_once(':') {
                if let (Ok(m),Ok(s)) = (m.parse::<u32>(),s.parse::<f32>()) {
                    if s.is_finite() && (0. ..60.).contains(&s) {
                        times.push(m as f32 * 60. + s);
                    }
                }
            }
            rest = tail;
        }
        for time in times { lines.push(Line { time, text:rest.chars().take(2048).collect() }); }
        if lines.len()>20000 { return Err("Lyrics file has too many timed lines.".into()); }
    }
    for line in &mut lines { line.time = (line.time + offset).max(0.); }
    lines.sort_by(|a,b|a.time.total_cmp(&b.time));
    if lines.is_empty() { Err("No valid timed lyrics. Choose an .lrc file with [mm:ss.xx] lines.".into()) } else { Ok(lines) }
}
fn read(path: &Path) -> Result<Vec<Line>,String> {
    if fs::metadata(path).map_err(|_|"Lyrics missing. Choose a local .lrc file.".to_string())?.len()>2*1024*1024 { return Err("Lyrics file is too large (maximum 2 MiB).".into()); }
    let bytes = fs::read(path).map_err(|e|format!("Cannot read lyrics: {e}"))?;
    let text = if bytes.starts_with(&[0xff,0xfe]) || bytes.starts_with(&[0xfe,0xff]) {
        let little=bytes[0]==0xff;
        let units:Vec<_>=bytes[2..].chunks_exact(2).map(|b|if little{u16::from_le_bytes([b[0],b[1]])}else{u16::from_be_bytes([b[0],b[1]])}).collect();
        String::from_utf16(&units).map_err(|_|"Invalid Unicode lyrics file.".to_string())?
    }else{String::from_utf8(bytes).map_err(|_|"Invalid lyrics encoding. Save the .lrc file as UTF-8 or UTF-16.".to_string())?};
    parse(&text)
}
#[derive(Default)]
pub struct Lyrics {
    target: Option<PathBuf>,
    pub path: Option<PathBuf>,
    pub lines: Vec<Line>,
    pub message: String,
    pub scrolled: Option<usize>,
    rx: Option<mpsc::Receiver<Result<Vec<Line>,String>>>,
}
impl Lyrics {
    pub fn track(&mut self, track: Option<PathBuf>) {
        if self.target==track { return; }
        self.target=track.clone();
        if let Some(track)=track { self.load(track.with_extension("lrc")); }
        else { self.rx=None; self.lines.clear(); self.path=None; self.message="Open a local track for timed lyrics.".into(); }
    }
    pub fn load(&mut self, path:PathBuf) {
        self.lines.clear(); self.scrolled=None; self.path=Some(path.clone()); self.message="Reading lyrics…".into();
        let (tx,rx)=mpsc::channel(); self.rx=Some(rx);
        thread::spawn(move||{ let _=tx.send(read(&path)); });
    }
    pub fn poll(&mut self) {
        if let Some(result)=self.rx.as_ref().and_then(|rx|rx.try_recv().ok()) {
            match result { Ok(lines)=>{self.lines=lines; self.message="Click a timed line to seek.".into();},Err(e)=>self.message=e }
            self.rx=None;
        }
    }
    pub fn current(&self, position:f32)->Option<usize> {
        self.lines.partition_point(|line|line.time<=position).checked_sub(1)
    }
}
#[cfg(test)]
mod tests {
    use super::*;
    #[test]
    fn arabic_english_repeated_times_offset_and_seek() {
        let lines=parse("\u{feff}[ar:Artist]\n[offset:-500]\n[00:03.00][00:06.5]مرحبا Hello 123\n[00:01.25]English 456\n[00:99]invalid").unwrap();
        assert_eq!(lines.len(),3); assert_eq!(lines[0].time,0.75);
        assert_eq!(lines[1].text,"مرحبا Hello 123"); assert_eq!(lines[2].time,6.);
        let lyrics=Lyrics{lines,..Default::default()};
        assert_eq!(lyrics.current(0.),None); assert_eq!(lyrics.current(7.),Some(2));
        assert_eq!(lyrics.current(2.5),Some(1)); assert_eq!(lyrics.current(0.8),Some(0));
        assert!(parse("untimed\n[00:NaN]broken").is_err());
    }
}
