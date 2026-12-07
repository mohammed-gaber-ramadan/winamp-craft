//! Music tag editor: read and write title, artist, album, track number and front cover.
//!
//! MP3 (ID3v2.3/2.4) and FLAC tags are rewritten here, keeping every other tag field and the
//! audio data byte-for-byte. MP4/M4A and WMA text fields go through the Windows property system
//! (Windows cannot store their cover art). Files are written to a temporary copy, checked, and
//! only then swapped in, so a failure never leaves a half-written song.
use std::path::{Path, PathBuf};

#[derive(Clone, Debug, Default, PartialEq)]
pub struct Fields { pub title: String, pub artist: String, pub album: String, pub track: u32 }

#[derive(Clone, Debug, PartialEq)]
pub struct Cover { pub mime: String, pub data: Vec<u8> }

#[derive(Clone, Debug, PartialEq)]
pub enum CoverEdit { Keep, Replace(Cover), Remove }

#[derive(Clone, Copy, Debug, PartialEq)]
pub enum Kind { Id3, Flac, Windows, Unsupported }
impl Kind {
    pub fn of(path: &Path) -> Kind {
        match path.extension().and_then(|e| e.to_str()).map(|e| e.to_lowercase()).as_deref() {
            Some("mp3") => Kind::Id3,
            Some("flac") => Kind::Flac,
            Some("m4a") | Some("mp4") | Some("wma") => Kind::Windows,
            _ => Kind::Unsupported,
        }
    }
    pub fn cover_supported(self) -> bool { matches!(self, Kind::Id3 | Kind::Flac) }
}

#[derive(Clone, Debug)]
pub struct Current { pub fields: Fields, pub cover: Option<Cover>, pub kind: Kind }

const MAX_FILE: u64 = 1024 * 1024 * 1024;
pub const MAX_COVER: usize = 10 * 1024 * 1024;

/// What kind of picture bytes these are (only PNG and JPEG are accepted as covers).
pub fn picture_mime(data: &[u8]) -> Option<&'static str> {
    if data.starts_with(b"\x89PNG\r\n\x1a\n") { Some("image/png") } else if data.starts_with(&[0xff, 0xd8, 0xff]) { Some("image/jpeg") } else { None }
}
fn picture_size(data: &[u8]) -> (u32, u32) {
    if data.starts_with(b"\x89PNG") && data.len() >= 24 {
        return (u32::from_be_bytes(data[16..20].try_into().unwrap()), u32::from_be_bytes(data[20..24].try_into().unwrap()));
    }
    let mut i = 2;
    while i + 9 < data.len() {
        if data[i] != 0xff { i += 1; continue; }
        let marker = data[i + 1];
        let len = u16::from_be_bytes([data[i + 2], data[i + 3]]) as usize;
        if matches!(marker, 0xC0..=0xC3 | 0xC5..=0xC7 | 0xC9..=0xCB | 0xCD..=0xCF) {
            return (u16::from_be_bytes([data[i + 7], data[i + 8]]) as u32, u16::from_be_bytes([data[i + 5], data[i + 6]]) as u32);
        }
        i += 2 + len;
    }
    (0, 0)
}

// ------------------------------------------------------------------------------------------------
// ID3v2

fn synchsafe(b: &[u8]) -> usize { b.iter().fold(0, |n, b| (n << 7) | (*b as usize & 127)) }
fn to_synchsafe(n: usize) -> [u8; 4] { [(n >> 21) as u8 & 127, (n >> 14) as u8 & 127, (n >> 7) as u8 & 127, n as u8 & 127] }
fn id3_text(b: &[u8]) -> String {
    if b.is_empty() { return String::new(); }
    let body = &b[1..];
    let text = match b[0] {
        1 | 2 => {
            let little = b[0] == 1 && !body.starts_with(&[0xfe, 0xff]);
            String::from_utf16_lossy(&body.chunks_exact(2).map(|p| if little { u16::from_le_bytes([p[0], p[1]]) } else { u16::from_be_bytes([p[0], p[1]]) }).filter(|u| *u != 0xfeff).collect::<Vec<_>>())
        }
        3 => String::from_utf8_lossy(body).into_owned(),
        _ => body.iter().map(|c| *c as char).collect(),
    };
    text.split('\0').next().unwrap_or("").to_owned()
}
struct Id3 { version: u8, frames: Vec<([u8; 4], [u8; 2], Vec<u8>)>, audio_start: usize }
fn parse_id3(data: &[u8]) -> Result<Option<Id3>, String> {
    if !(data.starts_with(b"ID3") && data.len() >= 10) { return Ok(None); }
    let version = data[3];
    if version != 3 && version != 4 { return Err("This MP3 uses an old tag layout (ID3v2.2) that can't be edited safely.".into()); }
    let flags = data[5];
    if flags & 0x80 != 0 { return Err("This MP3's tag uses unsynchronisation, which can't be edited safely.".into()); }
    let size = synchsafe(&data[6..10]);
    let end = 10 + size;
    if end > data.len() { return Err("The MP3 tag is damaged (it is longer than the file).".into()); }
    let audio_start = end + if version == 4 && flags & 0x10 != 0 { 10 } else { 0 };
    let mut i = 10;
    if flags & 0x40 != 0 && i + 4 <= end { i += if version == 4 { synchsafe(&data[i..i + 4]) } else { u32::from_be_bytes(data[i..i + 4].try_into().unwrap()) as usize + 4 }; }
    let mut frames = Vec::new();
    while i + 10 <= end {
        if data[i] == 0 { break; }
        let id: [u8; 4] = data[i..i + 4].try_into().unwrap();
        let n = if version == 4 { synchsafe(&data[i + 4..i + 8]) } else { u32::from_be_bytes(data[i + 4..i + 8].try_into().unwrap()) as usize };
        if i + 10 + n > end || !id.iter().all(|c| c.is_ascii_uppercase() || c.is_ascii_digit()) { break; }
        frames.push((id, [data[i + 8], data[i + 9]], data[i + 10..i + 10 + n].to_vec()));
        i += 10 + n;
    }
    Ok(Some(Id3 { version, frames, audio_start }))
}
fn apic_cover(b: &[u8]) -> Option<(u8, Cover)> {
    let encoding = *b.first()?;
    let mime_end = 1 + b[1..].iter().position(|c| *c == 0)?;
    let mime = String::from_utf8_lossy(&b[1..mime_end]).to_lowercase();
    let kind = *b.get(mime_end + 1)?;
    let mut j = mime_end + 2;
    if encoding == 1 || encoding == 2 { while j + 1 < b.len() && b[j..j + 2] != [0, 0] { j += 2; } j += 2; } else { while j < b.len() && b[j] != 0 { j += 1; } j += 1; }
    let data = b.get(j..)?.to_vec();
    let mime = picture_mime(&data).map(str::to_owned).unwrap_or(if mime.is_empty() { "image/jpeg".into() } else { mime });
    Some((kind, Cover { mime, data }))
}
fn text_frame(version: u8, text: &str) -> Vec<u8> {
    if version == 4 { let mut b = vec![3]; b.extend(text.as_bytes()); b }
    else { let mut b = vec![1, 0xff, 0xfe]; for u in text.encode_utf16() { b.extend(u.to_le_bytes()); } b }
}

// ------------------------------------------------------------------------------------------------
// FLAC

struct Flac { blocks: Vec<(u8, Vec<u8>)>, audio_start: usize }
fn parse_flac(data: &[u8]) -> Result<Flac, String> {
    if !data.starts_with(b"fLaC") { return Err("This FLAC file doesn't start with a FLAC header.".into()); }
    let mut i = 4;
    let mut blocks = Vec::new();
    loop {
        if i + 4 > data.len() { return Err("The FLAC tag area is damaged.".into()); }
        let kind = data[i] & 127;
        let last = data[i] & 128 != 0;
        let n = ((data[i + 1] as usize) << 16) | ((data[i + 2] as usize) << 8) | data[i + 3] as usize;
        i += 4;
        if i + n > data.len() { return Err("The FLAC tag area is damaged.".into()); }
        blocks.push((kind, data[i..i + n].to_vec()));
        i += n;
        if last { break; }
    }
    if blocks.first().map(|b| b.0) != Some(0) { return Err("The FLAC file has no stream information block.".into()); }
    Ok(Flac { blocks, audio_start: i })
}
fn vorbis_comments(b: &[u8]) -> (String, Vec<String>) {
    let mut out = Vec::new();
    let read = |j: usize| -> Option<u32> { b.get(j..j + 4).map(|s| u32::from_le_bytes(s.try_into().unwrap())) };
    let Some(vendor_len) = read(0) else { return ("Winamp Craft".into(), out) };
    let vendor_end = 4 + vendor_len as usize;
    let vendor = b.get(4..vendor_end).map(|v| String::from_utf8_lossy(v).into_owned()).unwrap_or_default();
    let mut j = vendor_end;
    let count = read(j).unwrap_or(0).min(65536);
    j += 4;
    for _ in 0..count {
        let Some(n) = read(j) else { break };
        j += 4;
        let Some(s) = b.get(j..j + n as usize) else { break };
        out.push(String::from_utf8_lossy(s).into_owned());
        j += n as usize;
    }
    (vendor, out)
}
fn comment_value(comments: &[String], key: &str) -> String {
    comments.iter().find_map(|c| c.split_once('=').filter(|(k, _)| k.eq_ignore_ascii_case(key)).map(|(_, v)| v.to_owned())).unwrap_or_default()
}
fn flac_picture(b: &[u8]) -> Option<(u32, Cover)> {
    let u = |j: usize| -> Option<u32> { b.get(j..j + 4).map(|s| u32::from_be_bytes(s.try_into().unwrap())) };
    let kind = u(0)?;
    let mime_len = u(4)? as usize;
    let mime = String::from_utf8_lossy(b.get(8..8 + mime_len)?).into_owned();
    let mut j = 8 + mime_len;
    let desc = u(j)? as usize;
    j += 4 + desc + 16;
    let n = u(j)? as usize;
    let data = b.get(j + 4..j + 4 + n)?.to_vec();
    Some((kind, Cover { mime, data }))
}
fn picture_block(cover: &Cover) -> Vec<u8> {
    let (w, h) = picture_size(&cover.data);
    let mut b = Vec::new();
    b.extend(3u32.to_be_bytes());
    b.extend((cover.mime.len() as u32).to_be_bytes()); b.extend(cover.mime.as_bytes());
    b.extend(0u32.to_be_bytes());
    for v in [w, h, 24, 0] { b.extend(v.to_be_bytes()); }
    b.extend((cover.data.len() as u32).to_be_bytes()); b.extend(&cover.data);
    b
}

// ------------------------------------------------------------------------------------------------
// Windows property system (MP4/M4A, WMA)

fn windows_store(path: &Path, write: bool) -> Result<windows::Win32::UI::Shell::PropertiesSystem::IPropertyStore, String> {
    use windows::{core::PCWSTR, Win32::{System::Com::*, UI::Shell::PropertiesSystem::*}};
    unsafe {
        let _ = CoInitializeEx(None, COINIT_MULTITHREADED);
        let w: Vec<u16> = path.to_string_lossy().encode_utf16().chain(Some(0)).collect();
        SHGetPropertyStoreFromParsingName(PCWSTR(w.as_ptr()), None, if write { GPS_READWRITE } else { GPS_DEFAULT })
            .map_err(|e| format!("Windows can't open this file's tags: {}", e.message()))
    }
}
fn key(name: &str) -> windows::Win32::Foundation::PROPERTYKEY {
    let w: Vec<u16> = name.encode_utf16().chain(Some(0)).collect();
    let mut key = Default::default();
    unsafe { let _ = windows::Win32::UI::Shell::PropertiesSystem::PSGetPropertyKeyFromName(windows::core::PCWSTR(w.as_ptr()), &mut key); }
    key
}
fn read_windows(path: &Path) -> Result<Fields, String> {
    let store = windows_store(path, false)?;
    unsafe {
        Ok(Fields {
            title: crate::library::text(&store, "System.Title"), artist: crate::library::text(&store, "System.Music.Artist"),
            album: crate::library::text(&store, "System.Music.AlbumTitle"), track: crate::library::number(&store, "System.Music.TrackNumber") as u32,
        })
    }
}
fn write_windows(path: &Path, f: &Fields) -> Result<(), String> {
    use windows::{core::PCWSTR, Win32::System::{Com::StructuredStorage::*, Variant::VT_UI4}};
    let store = windows_store(path, true)?;
    let fail = |what: &str, e: windows::core::Error| format!("Windows couldn't save the {what}: {}", e.message());
    unsafe {
        store.SetValue(&key("System.Title"), &PROPVARIANT::from(f.title.as_str())).map_err(|e| fail("title", e))?;
        let artist: Vec<u16> = f.artist.encode_utf16().chain(Some(0)).collect();
        let artists = if f.artist.is_empty() { InitPropVariantFromStringVector(None) } else { InitPropVariantFromStringVector(Some(&[PCWSTR(artist.as_ptr())])) }.map_err(|e| fail("artist", e))?;
        store.SetValue(&key("System.Music.Artist"), &artists).map_err(|e| fail("artist", e))?;
        store.SetValue(&key("System.Music.AlbumTitle"), &PROPVARIANT::from(f.album.as_str())).map_err(|e| fail("album", e))?;
        let mut track = PROPVARIANT::default();
        PropVariantChangeType(&mut track, &PROPVARIANT::from(f.track as u64), PROPVAR_CHANGE_FLAGS(0), VT_UI4).map_err(|e| fail("track number", e))?;
        store.SetValue(&key("System.Music.TrackNumber"), &track).map_err(|e| fail("track number", e))?;
        store.Commit().map_err(|e| format!("Windows couldn't save the tags: {}. Close other programs using the song and try again.", e.message()))
    }
}

// ------------------------------------------------------------------------------------------------

/// Read the editable tags of a song.
pub fn read(path: &Path) -> Result<Current, String> {
    let kind = Kind::of(path);
    match kind {
        Kind::Unsupported => Err("Editing tags in this file type isn't supported. Use MP3, FLAC, M4A or WMA.".into()),
        Kind::Windows => Ok(Current { fields: read_windows(path)?, cover: None, kind }),
        Kind::Id3 | Kind::Flac => {
            let data = std::fs::read(path).map_err(|e| format!("Cannot read the song: {e}"))?;
            read_bytes(&data, kind)
        }
    }
}
fn read_bytes(data: &[u8], kind: Kind) -> Result<Current, String> {
    let mut fields = Fields::default();
    let mut cover = None;
    if kind == Kind::Id3 {
        if let Some(tag) = parse_id3(data)? {
            for (id, _, b) in &tag.frames {
                match id {
                    b"TIT2" => fields.title = id3_text(b), b"TPE1" => fields.artist = id3_text(b), b"TALB" => fields.album = id3_text(b),
                    b"TRCK" => fields.track = id3_text(b).split('/').next().unwrap_or("").trim().parse().unwrap_or(0),
                    b"APIC" => if let Some((kind, c)) = apic_cover(b) { if cover.is_none() || kind == 3 { cover = Some(c); } },
                    _ => {}
                }
            }
        }
    } else {
        let flac = parse_flac(data)?;
        for (kind, b) in &flac.blocks {
            if *kind == 4 {
                let (_, c) = vorbis_comments(b);
                fields = Fields { title: comment_value(&c, "TITLE"), artist: comment_value(&c, "ARTIST"), album: comment_value(&c, "ALBUM"), track: comment_value(&c, "TRACKNUMBER").split('/').next().unwrap_or("").trim().parse().unwrap_or(0) };
            }
            if *kind == 6 { if let Some((k, c)) = flac_picture(b) { if cover.is_none() || k == 3 { cover = Some(c); } } }
        }
    }
    Ok(Current { fields, cover, kind })
}

/// Build the new file contents for MP3/FLAC; returns (bytes, where the untouched audio starts).
fn rewrite(data: &[u8], kind: Kind, f: &Fields, cover: &CoverEdit) -> Result<(Vec<u8>, usize, usize), String> {
    match kind {
        Kind::Id3 => {
            let tag = parse_id3(data)?;
            let (version, mut frames, audio_start) = match tag { Some(t) => (t.version, t.frames, t.audio_start), None => (3, Vec::new(), 0) };
            let total = frames.iter().find(|(id, _, _)| id == b"TRCK").and_then(|(_, _, b)| id3_text(b).split_once('/').map(|(_, t)| t.trim().to_owned()));
            frames.retain(|(id, _, b)| !matches!(id, b"TIT2" | b"TPE1" | b"TALB" | b"TRCK") && !(id == b"APIC" && *cover != CoverEdit::Keep && apic_cover(b).is_none_or(|(k, _)| k == 3 || k == 0)));
            let mut add = |id: &[u8; 4], text: &str| if !text.is_empty() { frames.push((*id, [0, 0], text_frame(version, text))); };
            add(b"TIT2", &f.title); add(b"TPE1", &f.artist); add(b"TALB", &f.album);
            if f.track > 0 { add(b"TRCK", &match &total { Some(t) if !t.is_empty() => format!("{}/{t}", f.track), _ => f.track.to_string() }); }
            if let CoverEdit::Replace(c) = cover {
                let mut b = vec![0]; b.extend(c.mime.as_bytes()); b.extend([0, 3, 0]); b.extend(&c.data);
                frames.push((*b"APIC", [0, 0], b));
            }
            let mut body = Vec::new();
            for (id, flags, b) in &frames {
                body.extend(id);
                if version == 4 { body.extend(to_synchsafe(b.len())); } else { body.extend((b.len() as u32).to_be_bytes()); }
                body.extend(flags); body.extend(b);
            }
            body.extend(std::iter::repeat_n(0u8, 2048));
            if body.len() >= 1 << 28 { return Err("The new tag is too large.".into()); }
            let mut out = b"ID3".to_vec();
            out.extend([version, 0, 0]); out.extend(to_synchsafe(body.len())); out.extend(body);
            let new_audio = out.len();
            let mut audio = data[audio_start..].to_vec();
            // Keep an old ID3v1 tag in step when the new text fits it.
            if audio.len() >= 128 && audio[audio.len() - 128..].starts_with(b"TAG") {
                let n = audio.len();
                let latin = |s: &str| s.chars().all(|c| (c as u32) < 256).then(|| s.chars().map(|c| c as u8).take(30).collect::<Vec<u8>>());
                for (text, at) in [(&f.title, 3), (&f.artist, 33), (&f.album, 63)] {
                    if let Some(bytes) = latin(text) { let field = &mut audio[n - 128 + at..n - 128 + at + 30]; field.fill(0); field[..bytes.len()].copy_from_slice(&bytes); }
                }
            }
            out.extend(audio);
            Ok((out, audio_start, new_audio))
        }
        Kind::Flac => {
            let flac = parse_flac(data)?;
            let mut blocks: Vec<(u8, Vec<u8>)> = Vec::new();
            let mut had_comments = false;
            for (kind, b) in flac.blocks {
                match kind {
                    1 => {}
                    4 => {
                        had_comments = true;
                        let (vendor, mut c) = vorbis_comments(&b);
                        c.retain(|e| !e.split_once('=').is_some_and(|(k, _)| ["TITLE", "ARTIST", "ALBUM", "TRACKNUMBER"].iter().any(|n| k.eq_ignore_ascii_case(n))));
                        blocks.push((4, comment_block(&vendor, c, f)));
                    }
                    6 if *cover != CoverEdit::Keep && flac_picture(&b).is_none_or(|(k, _)| k == 3 || k == 0) => {}
                    _ => blocks.push((kind, b)),
                }
            }
            if !had_comments { blocks.insert(1, (4, comment_block("Winamp Craft", Vec::new(), f))); }
            if let CoverEdit::Replace(c) = cover { blocks.push((6, picture_block(c))); }
            blocks.push((1, vec![0; 4096]));
            let mut out = b"fLaC".to_vec();
            let count = blocks.len();
            for (i, (kind, b)) in blocks.into_iter().enumerate() {
                if b.len() >= 1 << 24 { return Err("A picture is too large for a FLAC tag (maximum 16 MB).".into()); }
                out.push(kind | if i + 1 == count { 128 } else { 0 });
                out.extend(&(b.len() as u32).to_be_bytes()[1..]);
                out.extend(b);
            }
            let new_audio = out.len();
            out.extend(&data[flac.audio_start..]);
            Ok((out, flac.audio_start, new_audio))
        }
        _ => Err("Editing tags in this file type isn't supported.".into()),
    }
}
fn comment_block(vendor: &str, mut comments: Vec<String>, f: &Fields) -> Vec<u8> {
    for (k, v) in [("TITLE", f.title.clone()), ("ARTIST", f.artist.clone()), ("ALBUM", f.album.clone()), ("TRACKNUMBER", if f.track > 0 { f.track.to_string() } else { String::new() })] {
        if !v.is_empty() { comments.push(format!("{k}={v}")); }
    }
    let mut b = (vendor.len() as u32).to_le_bytes().to_vec();
    b.extend(vendor.as_bytes());
    b.extend((comments.len() as u32).to_le_bytes());
    for c in comments { b.extend((c.len() as u32).to_le_bytes()); b.extend(c.as_bytes()); }
    b
}

fn temp_path(path: &Path) -> PathBuf {
    let mut name = path.file_name().unwrap_or_default().to_os_string();
    name.push(".winamp-craft-saving");
    path.with_file_name(name)
}

/// Save new tags. Audio data is copied unchanged and verified before the original is replaced.
pub fn write(path: &Path, fields: &Fields, cover: &CoverEdit) -> Result<(), String> {
    let kind = Kind::of(path);
    if kind == Kind::Windows {
        if *cover != CoverEdit::Keep { return Err("Windows can't save cover art in this file type. Only the text fields can be changed.".into()); }
        return write_windows(path, fields);
    }
    if kind == Kind::Unsupported { return Err("Editing tags in this file type isn't supported. Use MP3, FLAC, M4A or WMA.".into()); }
    if let CoverEdit::Replace(c) = cover { if c.data.len() > MAX_COVER || picture_mime(&c.data).is_none() { return Err("Choose a PNG or JPEG picture up to 10 MB.".into()); } }
    let meta = std::fs::metadata(path).map_err(|e| format!("Cannot open the song: {e}"))?;
    if meta.permissions().readonly() { return Err("This song is read-only. Change its file properties and try again.".into()); }
    if meta.len() > MAX_FILE { return Err("This song is too large to edit here (over 1 GB).".into()); }
    let data = std::fs::read(path).map_err(|e| format!("Cannot read the song: {e}"))?;
    let (out, old_audio, new_audio) = rewrite(&data, kind, fields, cover)?;
    // Check the result before touching the original file.
    let check = read_bytes(&out, kind)?;
    if check.fields != *fields { return Err("The new tags didn't read back correctly. Nothing was changed.".into()); }
    let audio_same = if kind == Kind::Id3 {
        let (a, b) = (&data[old_audio..], &out[new_audio..]);
        a.len() == b.len() && (a.len() < 128 || a[..a.len() - 128] == b[..b.len() - 128])
    } else { data[old_audio..] == out[new_audio..] };
    if !audio_same { return Err("The audio didn't copy exactly. Nothing was changed.".into()); }
    let temp = temp_path(path);
    {
        use std::io::Write;
        let mut file = std::fs::File::create(&temp).map_err(|e| format!("Cannot write next to the song: {e}"))?;
        let written = file.write_all(&out).and_then(|_| file.sync_all());
        if let Err(e) = written { drop(file); let _ = std::fs::remove_file(&temp); return Err(format!("Cannot write next to the song: {e}")); }
    }
    let mut last = String::new();
    for _ in 0..20 {
        match std::fs::rename(&temp, path) {
            Ok(()) => return Ok(()),
            Err(e) => { last = e.to_string(); std::thread::sleep(std::time::Duration::from_millis(100)); }
        }
    }
    let _ = std::fs::remove_file(&temp);
    Err(format!("The song is in use by another program, so it wasn't changed ({last})."))
}

/// Decode a PNG or JPEG into a small RGBA preview with Windows' image decoder.
pub fn preview(data: &[u8], max: u32) -> Option<([usize; 2], Vec<u8>)> {
    use windows::Win32::{Graphics::Imaging::*, System::Com::*};
    unsafe {
        let _ = CoInitializeEx(None, COINIT_MULTITHREADED);
        let factory: IWICImagingFactory = CoCreateInstance(&CLSID_WICImagingFactory, None, CLSCTX_INPROC_SERVER).ok()?;
        let stream = factory.CreateStream().ok()?;
        stream.InitializeFromMemory(data).ok()?;
        let decoder = factory.CreateDecoderFromStream(&stream, std::ptr::null(), WICDecodeMetadataCacheOnDemand).ok()?;
        let frame = decoder.GetFrame(0).ok()?;
        let (mut w, mut h) = (0, 0);
        frame.GetSize(&mut w, &mut h).ok()?;
        if w == 0 || h == 0 || w > 16384 || h > 16384 { return None; }
        let scale = (max as f32 / w.max(h) as f32).min(1.);
        let (tw, th) = (((w as f32 * scale) as u32).max(1), ((h as f32 * scale) as u32).max(1));
        let scaler = factory.CreateBitmapScaler().ok()?;
        scaler.Initialize(&frame, tw, th, WICBitmapInterpolationModeFant).ok()?;
        let converter = factory.CreateFormatConverter().ok()?;
        converter.Initialize(&scaler, &GUID_WICPixelFormat32bppRGBA, WICBitmapDitherTypeNone, None, 0., WICBitmapPaletteTypeCustom).ok()?;
        let mut pixels = vec![0; tw as usize * th as usize * 4];
        converter.CopyPixels(std::ptr::null(), tw * 4, &mut pixels).ok()?;
        Some(([tw as usize, th as usize], pixels))
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    fn png() -> Vec<u8> {
        let mut out = Vec::new();
        image::write_buffer_with_format(&mut std::io::Cursor::new(&mut out), &[200, 30, 30, 255].repeat(4), 2, 2, image::ColorType::Rgba8, image::ImageFormat::Png).unwrap();
        out
    }
    fn temp_dir(name: &str) -> PathBuf {
        let dir = std::env::temp_dir().join(format!("winamp-craft-tags-{name}-{}", std::process::id()));
        let _ = std::fs::remove_dir_all(&dir); std::fs::create_dir_all(&dir).unwrap(); dir
    }
    fn mp3_fixture() -> Vec<u8> {
        // ID3v2.3 with a title and an unrelated comment frame, fake audio, and an ID3v1 tag.
        let mut frames = Vec::new();
        for (id, body) in [(b"TIT2", text_frame(3, "Old title")), (b"COMM", b"\0eng\0keep me".to_vec())] {
            frames.extend(id); frames.extend((body.len() as u32).to_be_bytes()); frames.extend([0, 0]); frames.extend(body);
        }
        let mut data = b"ID3\x03\0\0".to_vec(); data.extend(to_synchsafe(frames.len())); data.extend(frames);
        data.extend((0..5000u32).map(|i| (i * 7 % 251) as u8));
        let mut v1 = b"TAG".to_vec(); v1.extend(std::iter::repeat_n(0u8, 125)); data.extend(v1);
        data
    }
    #[test]
    fn mp3_round_trip_keeps_audio_and_other_frames() {
        let dir = temp_dir("mp3");
        let path = dir.join("song.mp3");
        let original = mp3_fixture();
        std::fs::write(&path, &original).unwrap();
        let fields = Fields { title: "عنوان جديد – New".into(), artist: "Artist".into(), album: "Album".into(), track: 7 };
        let cover = Cover { mime: "image/png".into(), data: png() };
        write(&path, &fields, &CoverEdit::Replace(cover.clone())).unwrap();
        let saved = std::fs::read(&path).unwrap();
        let now = read(&path).unwrap();
        assert_eq!(now.fields, fields);
        assert_eq!(now.cover, Some(cover));
        assert!(saved.windows(7).any(|w| w == b"keep me"), "unrelated frame kept");
        let old_audio = &original[parse_id3(&original).unwrap().unwrap().audio_start..];
        let new_audio = &saved[parse_id3(&saved).unwrap().unwrap().audio_start..];
        assert_eq!(old_audio[..old_audio.len() - 128], new_audio[..new_audio.len() - 128]);
        // ID3v1: the Arabic title cannot be stored there, the Latin artist can.
        assert_eq!(&new_audio[new_audio.len() - 95..new_audio.len() - 89], b"Artist");
        assert_eq!(new_audio[new_audio.len() - 125], 0);
        write(&path, &Fields { track: 0, ..fields.clone() }, &CoverEdit::Remove).unwrap();
        let now = read(&path).unwrap();
        assert_eq!(now.cover, None); assert_eq!(now.fields.track, 0);
        assert!(!temp_path(&path).exists());
        let _ = std::fs::remove_dir_all(dir);
    }
    #[test]
    fn flac_round_trip_keeps_stream_info_and_audio() {
        let dir = temp_dir("flac");
        let path = dir.join("song.flac");
        let mut data = b"fLaC".to_vec();
        data.push(0); data.extend(&34u32.to_be_bytes()[1..]); data.extend([9u8; 34]);
        let comments = comment_block("test vendor", vec!["GENRE=Pop".into(), "TITLE=Old".into()], &Fields::default());
        data.push(0x84); data.extend(&(comments.len() as u32).to_be_bytes()[1..]); data.extend(comments);
        let audio: Vec<u8> = (0..4000u32).map(|i| (i % 253) as u8).collect();
        data.extend(&audio);
        std::fs::write(&path, &data).unwrap();
        let fields = Fields { title: "أغنية".into(), artist: "فنان".into(), album: "ألبوم".into(), track: 3 };
        write(&path, &fields, &CoverEdit::Replace(Cover { mime: "image/png".into(), data: png() })).unwrap();
        let saved = std::fs::read(&path).unwrap();
        assert!(saved.ends_with(&audio));
        assert_eq!(&saved[8..42], &[9u8; 34]);
        let now = read(&path).unwrap();
        assert_eq!(now.fields, fields);
        assert!(now.cover.is_some());
        assert!(saved.windows(9).any(|w| w == b"GENRE=Pop"));
        let _ = std::fs::remove_dir_all(dir);
    }
    #[test]
    fn refuses_unsafe_inputs_without_touching_the_file() {
        let dir = temp_dir("refuse");
        let path = dir.join("song.mp3");
        let mut old = b"ID3\x02\0\0\0\0\0\0".to_vec(); old.extend([1, 2, 3]);
        std::fs::write(&path, &old).unwrap();
        assert!(write(&path, &Fields::default(), &CoverEdit::Keep).is_err());
        assert_eq!(std::fs::read(&path).unwrap(), old);
        assert!(write(&dir.join("a.ogg"), &Fields::default(), &CoverEdit::Keep).is_err());
        let bad = CoverEdit::Replace(Cover { mime: "image/gif".into(), data: b"GIF89a".to_vec() });
        std::fs::write(&path, mp3_fixture()).unwrap();
        assert!(write(&path, &Fields::default(), &bad).is_err());
        assert_eq!(picture_size(&png()), (2, 2));
        assert!(preview(&png(), 64).is_some());
        let _ = std::fs::remove_dir_all(dir);
    }
}
