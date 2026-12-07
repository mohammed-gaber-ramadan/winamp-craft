//! Offline lyrics: a matching .lrc file, or lyrics embedded in the song (ID3 USLT/SYLT, FLAC
//! LYRICS comments, or what Windows reports). Timed lines always follow the audio clock.
use std::{io::Read, path::{Path, PathBuf}, sync::mpsc, fs, thread};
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
fn decode(bytes: Vec<u8>) -> Result<String, String> {
    if bytes.starts_with(&[0xff,0xfe]) || bytes.starts_with(&[0xfe,0xff]) {
        let little=bytes[0]==0xff;
        let units:Vec<_>=bytes[2..].chunks_exact(2).map(|b|if little{u16::from_le_bytes([b[0],b[1]])}else{u16::from_be_bytes([b[0],b[1]])}).collect();
        String::from_utf16(&units).map_err(|_|"Invalid Unicode lyrics file.".to_string())
    }else{String::from_utf8(bytes).map_err(|_|"Invalid lyrics encoding. Save the .lrc file as UTF-8 or UTF-16.".to_string())}
}
fn read(path: &Path) -> Result<Vec<Line>,String> {
    if fs::metadata(path).map_err(|_|"Lyrics missing. Choose a local .lrc file.".to_string())?.len()>2*1024*1024 { return Err("Lyrics file is too large (maximum 2 MiB).".into()); }
    let bytes = fs::read(path).map_err(|e|format!("Cannot read lyrics: {e}"))?;
    parse(&decode(bytes)?)
}

/// Lyrics found for a song, timed or plain.
#[derive(Clone, Debug, PartialEq)]
pub struct Loaded { pub lines: Vec<Line>, pub synced: bool, pub source: &'static str }

/// Plain text becomes timed lyrics when it is in LRC form, otherwise one line per row.
pub fn from_text(text: &str, source: &'static str) -> Option<Loaded> {
    let text = text.trim_matches(|c: char| c == '\0' || c.is_whitespace() || c == '\u{feff}');
    if text.is_empty() { return None; }
    if let Ok(lines) = parse(text) { return Some(Loaded { lines, synced: true, source }); }
    let lines: Vec<Line> = text.lines().take(5000).map(|l| Line { time: 0., text: l.trim().chars().take(2048).collect() }).collect();
    Some(Loaded { lines, synced: false, source })
}

fn synchsafe(b: &[u8]) -> usize { b.iter().fold(0, |n, b| (n << 7) | (*b as usize & 127)) }
/// Decode an ID3 text run of the given encoding up to its terminator; returns text and bytes used.
fn id3_string(encoding: u8, b: &[u8]) -> (String, usize) {
    if encoding == 1 || encoding == 2 {
        let mut end = 0;
        while end + 1 < b.len() && !(b[end] == 0 && b[end + 1] == 0) { end += 2; }
        let raw = &b[..end.min(b.len())];
        let little = encoding == 1 && !raw.starts_with(&[0xfe, 0xff]);
        let units: Vec<u16> = raw.chunks_exact(2).map(|p| if little { u16::from_le_bytes([p[0], p[1]]) } else { u16::from_be_bytes([p[0], p[1]]) }).filter(|u| *u != 0xfeff).collect();
        (String::from_utf16_lossy(&units), (end + 2).min(b.len()))
    } else {
        let end = b.iter().position(|x| *x == 0).unwrap_or(b.len());
        let text = if encoding == 3 { String::from_utf8_lossy(&b[..end]).into_owned() } else { b[..end].iter().map(|c| *c as char).collect() };
        (text, (end + 1).min(b.len()))
    }
}
/// Lyrics stored inside an MP3 (ID3v2.3/2.4) or FLAC file.
pub fn embedded_in(data: &[u8]) -> Option<Loaded> {
    if data.starts_with(b"ID3") && data.len() >= 10 {
        let version = data[3];
        let end = (10 + synchsafe(&data[6..10])).min(data.len());
        let mut i = 10;
        if data[5] & 0x40 != 0 && i + 4 <= end { i += if version == 4 { synchsafe(&data[i..i + 4]) } else { u32::from_be_bytes(data[i..i + 4].try_into().unwrap()) as usize + 4 }; }
        let mut plain = None;
        while i + 10 <= end {
            let id = &data[i..i + 4];
            let n = if version == 4 { synchsafe(&data[i + 4..i + 8]) } else { u32::from_be_bytes(data[i + 4..i + 8].try_into().unwrap()) as usize };
            if n == 0 || i + 10 + n > end { break; }
            let b = &data[i + 10..i + 10 + n];
            if id == b"SYLT" && b.len() > 6 && b[4] == 2 {
                // encoding, language, time format (2 = milliseconds), content type, descriptor
                let encoding = b[0];
                let (_, used) = id3_string(encoding, &b[6..]);
                let mut j = 6 + used;
                let mut lines = Vec::new();
                while j < b.len() && lines.len() < 20000 {
                    let (text, used) = id3_string(encoding, &b[j..]);
                    j += used;
                    if j + 4 > b.len() { break; }
                    let ms = u32::from_be_bytes(b[j..j + 4].try_into().unwrap());
                    j += 4;
                    lines.push(Line { time: ms as f32 / 1000., text: text.trim_start_matches('\n').to_owned() });
                }
                lines.sort_by(|a, b| a.time.total_cmp(&b.time));
                if !lines.is_empty() { return Some(Loaded { lines, synced: true, source: "Embedded timed lyrics" }); }
            }
            if id == b"USLT" && b.len() > 4 && plain.is_none() {
                let (_, used) = id3_string(b[0], &b[4..]);
                let (text, _) = id3_string(b[0], &b[4 + used..]);
                plain = from_text(&text, "Embedded lyrics");
            }
            i += 10 + n;
        }
        return plain;
    }
    if data.starts_with(b"fLaC") {
        let mut i = 4;
        while i + 4 <= data.len() {
            let kind = data[i] & 127;
            let last = data[i] & 128 != 0;
            let n = ((data[i + 1] as usize) << 16) | ((data[i + 2] as usize) << 8) | data[i + 3] as usize;
            i += 4;
            if i + n > data.len() { break; }
            let b = &data[i..i + n];
            if kind == 4 && b.len() >= 8 {
                let mut j = 4 + u32::from_le_bytes(b[..4].try_into().unwrap()) as usize;
                if j + 4 <= b.len() {
                    let count = u32::from_le_bytes(b[j..j + 4].try_into().unwrap()).min(4096);
                    j += 4;
                    let mut found = None;
                    for _ in 0..count {
                        if j + 4 > b.len() { break; }
                        let len = u32::from_le_bytes(b[j..j + 4].try_into().unwrap()) as usize;
                        j += 4;
                        if j + len > b.len() { break; }
                        if let Ok(s) = std::str::from_utf8(&b[j..j + len]) {
                            if let Some((k, v)) = s.split_once('=') {
                                let key = k.to_uppercase();
                                if key == "SYNCEDLYRICS" || key == "LYRICS" || key == "UNSYNCEDLYRICS" {
                                    if let Some(loaded) = from_text(v, "Embedded lyrics") {
                                        if loaded.synced || found.is_none() { found = Some(loaded); }
                                    }
                                }
                            }
                        }
                        j += len;
                    }
                    if found.is_some() { return found; }
                }
            }
            i += n;
            if last { break; }
        }
    }
    None
}
/// Lyrics Windows reads from other formats (for example MP4 or WMA files).
fn windows_lyrics(track: &Path) -> Option<Loaded> {
    use windows::{core::PCWSTR, Win32::{Foundation::PROPERTYKEY, System::Com::*, UI::Shell::PropertiesSystem::*}};
    unsafe {
        let _ = CoInitializeEx(None, COINIT_MULTITHREADED);
        let w: Vec<u16> = track.to_string_lossy().encode_utf16().chain(Some(0)).collect();
        let store: IPropertyStore = SHGetPropertyStoreFromParsingName(PCWSTR(w.as_ptr()), None, GPS_DEFAULT).ok()?;
        let name: Vec<u16> = "System.Music.Lyrics".encode_utf16().chain(Some(0)).collect();
        let mut key = PROPERTYKEY::default();
        PSGetPropertyKeyFromName(PCWSTR(name.as_ptr()), &mut key).ok()?;
        let value = store.GetValue(&key).ok()?;
        let text = windows::core::BSTR::try_from(&value).ok()?.to_string();
        from_text(&text, "Embedded lyrics")
    }
}
/// Find lyrics for a song: a same-name .lrc file first, then lyrics stored in the song.
pub fn for_track(track: &Path) -> Result<Loaded, String> {
    let lrc = track.with_extension("lrc");
    if lrc.is_file() { return read(&lrc).map(|lines| Loaded { lines, synced: true, source: "Matching .lrc file" }); }
    let mut data = Vec::new();
    if let Ok(file) = fs::File::open(track) { let _ = file.take(16 * 1024 * 1024).read_to_end(&mut data); }
    embedded_in(&data).or_else(|| windows_lyrics(track))
        .ok_or_else(|| "No lyrics found. Add a matching .lrc file or embed lyrics in the song.".to_string())
}

#[derive(Default)]
pub struct Lyrics {
    target: Option<PathBuf>,
    pub path: Option<PathBuf>,
    pub lines: Vec<Line>,
    pub synced: bool,
    pub source: &'static str,
    pub message: String,
    pub scrolled: Option<usize>,
    rx: Option<mpsc::Receiver<Result<Loaded,String>>>,
}
impl Lyrics {
    pub fn track(&mut self, track: Option<PathBuf>) {
        if self.target==track { return; }
        self.target=track.clone();
        self.lines.clear(); self.scrolled=None; self.synced=false; self.source="";
        if let Some(track)=track {
            self.path=Some(track.with_extension("lrc")); self.message="Reading lyrics…".into();
            let (tx,rx)=mpsc::channel(); self.rx=Some(rx);
            thread::spawn(move||{ let _=tx.send(for_track(&track)); });
        }
        else { self.rx=None; self.path=None; self.message="Open a local track for timed lyrics.".into(); }
    }
    /// Look for lyrics again (after adding an .lrc file or editing tags).
    pub fn reload(&mut self) { let target=self.target.take(); self.track(target); }
    /// Use a specific .lrc file chosen by the person.
    pub fn load(&mut self, path:PathBuf) {
        self.lines.clear(); self.scrolled=None; self.path=Some(path.clone()); self.message="Reading lyrics…".into();
        let (tx,rx)=mpsc::channel(); self.rx=Some(rx);
        thread::spawn(move||{ let _=tx.send(read(&path).map(|lines|Loaded{lines,synced:true,source:"Chosen .lrc file"})); });
    }
    pub fn poll(&mut self) {
        if let Some(result)=self.rx.as_ref().and_then(|rx|rx.try_recv().ok()) {
            match result {
                Ok(loaded)=>{self.message=if loaded.synced{"Click a timed line to seek.".into()}else{"These lyrics have no timestamps.".into()};self.lines=loaded.lines;self.synced=loaded.synced;self.source=loaded.source;},
                Err(e)=>{self.message=e;self.synced=false;}
            }
            self.rx=None;
        }
    }
    pub fn current(&self, position:f32)->Option<usize> {
        if !self.synced { return None; }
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
        let lyrics=Lyrics{lines,synced:true,..Default::default()};
        assert_eq!(lyrics.current(0.),None); assert_eq!(lyrics.current(7.),Some(2));
        assert_eq!(lyrics.current(2.5),Some(1)); assert_eq!(lyrics.current(0.8),Some(0));
        assert!(parse("untimed\n[00:NaN]broken").is_err());
    }
    fn id3(frames: &[(&[u8; 4], Vec<u8>)]) -> Vec<u8> {
        let body: Vec<u8> = frames.iter().flat_map(|(id, b)| { let mut f = id.to_vec(); f.extend((b.len() as u32).to_be_bytes()); f.extend([0, 0]); f.extend(b); f }).collect();
        let n = body.len();
        let mut tag = b"ID3\x03\0\0".to_vec();
        tag.extend([(n >> 21) as u8 & 127, (n >> 14) as u8 & 127, (n >> 7) as u8 & 127, n as u8 & 127]);
        tag.extend(body); tag
    }
    #[test]
    fn embedded_mp3_plain_timed_and_arabic_lyrics() {
        let mut uslt = vec![3]; uslt.extend(b"ara"); uslt.push(0); uslt.extend("سطر أول\nSecond line".as_bytes());
        let found = embedded_in(&id3(&[(b"USLT", uslt)])).unwrap();
        assert!(!found.synced); assert_eq!(found.lines[0].text, "سطر أول"); assert_eq!(found.lines.len(), 2);
        let mut lrc = vec![3]; lrc.extend(b"eng"); lrc.push(0); lrc.extend(b"[00:01.00]One\n[00:02.50]Two");
        assert!(embedded_in(&id3(&[(b"USLT", lrc)])).unwrap().synced);
        let mut sylt = vec![1]; sylt.extend(b"eng"); sylt.extend([2, 1]); sylt.extend([0xff, 0xfe, 0, 0]);
        for (text, ms) in [("أهلا", 1500u32), ("Hello", 500)] {
            sylt.extend([0xff, 0xfe]); for u in text.encode_utf16() { sylt.extend(u.to_le_bytes()); } sylt.extend([0, 0]); sylt.extend(ms.to_be_bytes());
        }
        let timed = embedded_in(&id3(&[(b"SYLT", sylt)])).unwrap();
        assert!(timed.synced); assert_eq!(timed.lines[0].text, "Hello"); assert_eq!(timed.lines[1].time, 1.5); assert_eq!(timed.lines[1].text, "أهلا");
    }
    #[test]
    fn embedded_flac_lyrics_comment() {
        let comment = "LYRICS=[00:00.50]Line".as_bytes();
        let mut block = 4u32.to_le_bytes().to_vec(); block.extend(b"test"); block.extend(1u32.to_le_bytes()); block.extend((comment.len() as u32).to_le_bytes()); block.extend(comment);
        let mut flac = b"fLaC".to_vec(); flac.push(0x84); flac.extend(&(block.len() as u32).to_be_bytes()[1..]); flac.extend(block);
        let found = embedded_in(&flac).unwrap();
        assert!(found.synced); assert_eq!(found.lines[0].time, 0.5);
        assert!(embedded_in(b"RIFF....").is_none());
    }
}
