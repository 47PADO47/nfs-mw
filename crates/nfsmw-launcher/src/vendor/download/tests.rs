use super::*;
use sha2::{Digest, Sha256};
use std::io::{Cursor, Write};
use std::net::TcpListener;
use zip::{ZipWriter, write::SimpleFileOptions};

fn fixture() -> (Pack, Vec<u8>) {
    let mut zip = ZipWriter::new(Cursor::new(Vec::new()));
    let name = "bin/x64/demo.dll";
    let content = b"test payload";
    zip.start_file(name, SimpleFileOptions::default().compression_method(zip::CompressionMethod::Deflated)).unwrap();
    zip.write_all(content).unwrap();
    let bytes = zip.finish().unwrap().into_inner();
    let mut archive = ZipArchive::new(Cursor::new(&bytes)).unwrap();
    let member = archive.by_index(0).unwrap();
    let hash = |data: &[u8]| format!("{:x}", Sha256::digest(data));
    let entry = Entry {
        path: name.into(),
        name: "demo.dll".into(),
        size: content.len() as u64,
        offset: member.data_start().unwrap(),
        compressed: member.compressed_size(),
        sha256: hash(content),
    };
    let pack = Pack {
        version: "1".into(),
        loose: false,
        url: String::new(),
        size: bytes.len() as u64,
        sha256: hash(&bytes),
        files: vec![entry],
    };
    drop(member);
    drop(archive);
    (pack, bytes)
}

#[test]
fn loopback_ranges_and_full_fallback_both_validate_the_same_payload() {
    for partial in [true, false] {
        let (mut pack, bytes) = fixture();
        let listener = TcpListener::bind("127.0.0.1:0").unwrap();
        pack.url = format!("http://{}/test.zip", listener.local_addr().unwrap());
        let start = pack.files[0].offset as usize;
        let end = start + pack.files[0].compressed as usize;
        let server = std::thread::spawn(move || {
            for request in 0..2 {
                let (mut stream, _) = listener.accept().unwrap();
                let mut buf = [0; 4096];
                let n = stream.read(&mut buf).unwrap();
                let headers = String::from_utf8_lossy(&buf[..n]).to_ascii_lowercase();
                if request == 0 {
                    assert!(headers.contains(&format!("range: bytes={start}-{}", end - 1)));
                    if !partial {
                        stream
                            .write_all(
                                b"HTTP/1.1 416 Range Not Satisfiable\r\nContent-Length: 0\r\nConnection: close\r\n\r\n",
                            )
                            .unwrap();
                        continue;
                    }
                    write!(stream,"HTTP/1.1 206 Partial Content\r\nContent-Range: bytes {start}-{}/{}\r\nContent-Length: {}\r\nConnection: close\r\n\r\n",end-1,bytes.len(),end-start).unwrap();
                    stream.write_all(&bytes[start..end]).unwrap();
                    return;
                }
                assert!(!headers.contains("range:"));
                write!(stream, "HTTP/1.1 200 OK\r\nContent-Length: {}\r\nConnection: close\r\n\r\n", bytes.len())
                    .unwrap();
                stream.write_all(&bytes).unwrap();
            }
        });
        let dir = tempfile::tempdir().unwrap();
        download(&pack, dir.path(), &Progress::default(), &Github::test_client()).unwrap();
        server.join().unwrap();
        assert!(pack.files[0].valid(dir.path()));
        assert_eq!(dir.path().read_dir().unwrap().count(), 1);
    }
}

struct Full(Vec<u8>);
impl Source for Full {
    fn range(&self, _: &Pack, _: &Entry) -> Result<Option<Box<dyn Read>>> {
        Ok(None)
    }
    fn full(&self, _: &Pack) -> Result<Box<dyn Read>> {
        Ok(Box::new(Cursor::new(self.0.clone())))
    }
    fn file(&self, _: &Pack, _: &Entry) -> Result<Box<dyn Read>> {
        self.full(&fixture().0)
    }
}

#[test]
fn altered_archives_wrong_payloads_and_cancel_do_not_publish() {
    let (mut pack, bytes) = fixture();
    for case in 0..3 {
        let dir = tempfile::tempdir().unwrap();
        let progress = Progress::default();
        let mut data = bytes.clone();
        match case {
            0 => data[0] ^= 1,
            1 => progress.stop(),
            _ => pack.files[0].sha256 = "0".repeat(64),
        }
        assert!(download(&pack, dir.path(), &progress, &Full(data)).is_err());
        assert!(!pack.files[0].valid(dir.path()));
    }
}

#[test]
fn a_set_served_file_by_file_is_checked_like_an_archive() {
    let (mut pack, _) = fixture();
    pack.loose = true;
    let content = b"test payload".to_vec();
    let dir = tempfile::tempdir().unwrap();
    download(&pack, dir.path(), &Progress::default(), &Full(content.clone())).unwrap();
    assert!(pack.files[0].valid(dir.path()));
    for wrong in [b"test payl0ad".to_vec(), [content.clone(), content].concat()] {
        let dir = tempfile::tempdir().unwrap();
        assert!(download(&pack, dir.path(), &Progress::default(), &Full(wrong)).is_err());
        assert!(!pack.files[0].valid(dir.path()));
    }
}
