use std::{fs, io, path::Path};

pub fn write_transcript(path: &Path, text: &str) -> io::Result<()> {
    fs::write(path, text)
}

#[cfg(test)]
mod tests {
    use super::write_transcript;
    use std::{fs, path::PathBuf, time::{SystemTime, UNIX_EPOCH}};

    #[test]
    fn writes_exact_unicode_text_as_utf8_without_a_bom() {
        let dir = std::env::temp_dir().join(format!("youtube-transcript-test-{}-{}", std::process::id(), SystemTime::now().duration_since(UNIX_EPOCH).unwrap().as_nanos()));
        fs::create_dir_all(&dir).unwrap();
        let path: PathBuf = dir.join("captions.txt");
        let text = "===== es =====\r\n¡Hola, café! 😀\r\n";
        write_transcript(&path, text).unwrap();
        let bytes = fs::read(&path).unwrap();
        assert_eq!(bytes, text.as_bytes());
        assert!(!bytes.starts_with(&[0xEF, 0xBB, 0xBF]));
        let _ = fs::remove_dir_all(dir);
    }
}
