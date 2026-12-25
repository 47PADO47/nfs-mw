use super::*;

const KEY: CacheKey = [1; 32];
const DAY: Duration = Duration::from_secs(24 * 60 * 60);

struct Scratch(PathBuf);
impl Scratch {
    fn new(name: &str) -> Self {
        let dir = std::env::temp_dir().join(format!("save-store-cache-{name}-{}", std::process::id()));
        let _ = fs::remove_dir_all(&dir);
        Self(dir)
    }
    fn files(&self) -> usize {
        fs::read_dir(&self.0).unwrap().count()
    }
}
impl Drop for Scratch {
    fn drop(&mut self) {
        let _ = fs::remove_dir_all(&self.0);
    }
}

fn age(path: &Path, days: u32) {
    File::options().write(true).open(path).unwrap().set_modified(SystemTime::now() - DAY * days).unwrap();
}

#[test]
fn what_is_stored_comes_back_under_its_own_key_only() {
    let scratch = Scratch::new("back");
    let cache = FileCache::new(&scratch.0, 1000);
    assert_eq!(cache.get(&KEY), None, "no folder yet");
    cache.put(&KEY, &[b"two ", b"parts"]).unwrap();
    assert_eq!(cache.get(&KEY).as_deref(), Some(b"two parts".as_slice()));
    assert_eq!(cache.get(&[2; 32]), None);
    let same_name = std::array::from_fn(|at| if at < NAME_BYTES { 1 } else { 9 });
    assert_eq!(cache.get(&same_name), None, "a key whose file has the same name");
    cache.put(&KEY, &[]).unwrap();
    assert_eq!(cache.get(&KEY), Some(Vec::new()));
    assert_eq!(scratch.files(), 1);
}

#[test]
fn a_damaged_or_half_written_entry_counts_as_missing_and_is_stored_again() {
    let scratch = Scratch::new("damaged");
    let cache = FileCache::new(&scratch.0, 1000);
    cache.put(&KEY, &[b"content"]).unwrap();
    let path = cache.path(&KEY);
    let whole = fs::read(&path).unwrap();
    for at in 0..whole.len() {
        let mut damaged = whole.clone();
        damaged[at] ^= 1;
        fs::write(&path, &damaged).unwrap();
        assert_eq!(cache.get(&KEY), None, "byte {at} changed");
        fs::write(&path, &whole[..at]).unwrap();
        assert_eq!(cache.get(&KEY), None, "cut at {at}");
    }
    fs::write(&path, [whole.as_slice(), b"more"].concat()).unwrap();
    assert_eq!(cache.get(&KEY), None, "longer");
    cache.put(&KEY, &[b"content"]).unwrap();
    assert_eq!(cache.get(&KEY).as_deref(), Some(b"content".as_slice()));
}

#[test]
fn the_entries_unused_the_longest_go_when_the_limit_is_reached() {
    let scratch = Scratch::new("limit");
    // Room for three entries of 100 bytes with their checks.
    let cache = FileCache::new(&scratch.0, 3 * 132);
    for n in 1..=3 {
        cache.put(&[n; 32], &[&[n; 100]]).unwrap();
        age(&cache.path(&[n; 32]), 10 - u32::from(n));
    }
    assert!(cache.get(&[1; 32]).is_some(), "the oldest is used again");
    cache.put(&[4; 32], &[&[4; 100]]).unwrap();
    let left: Vec<u8> = (1..=4).filter(|&n| cache.get(&[n; 32]).is_some()).collect();
    assert_eq!(left, [1, 3, 4]);
    cache.put(&[5; 32], &[&[5; 1000]]).unwrap();
    assert_eq!(cache.get(&[5; 32]), None, "larger than the limit");
    assert_eq!(scratch.files(), 3, "and nothing went for it");
}

#[test]
fn leftovers_of_a_stopped_program_go_and_other_files_stay() {
    let scratch = Scratch::new("leftovers");
    let cache = FileCache::new(&scratch.0, 200);
    fs::create_dir_all(&scratch.0).unwrap();
    let name = hex(&KEY[..NAME_BYTES]);
    let (old, fresh) = (scratch.0.join(format!("{name}.12-0.tmp")), scratch.0.join(format!("{name}.13-0.tmp")));
    let other = scratch.0.join("notes.txt");
    for path in [&old, &fresh, &other] {
        fs::write(path, [0; 500]).unwrap();
    }
    age(&old, 1);
    age(&other, 100);
    cache.put(&KEY, &[b"content"]).unwrap();
    assert!(!old.exists());
    assert!(fresh.exists(), "another program may be writing it");
    assert!(other.exists());
    assert!(cache.get(&KEY).is_some());
}

#[test]
fn a_folder_that_cannot_be_made_only_reports_it() {
    let scratch = Scratch::new("refused");
    fs::write(&scratch.0, "a file where the folder should be").unwrap();
    let cache = FileCache::new(&scratch.0, 1000);
    assert!(cache.put(&KEY, &[b"content"]).is_err());
    assert_eq!(cache.get(&KEY), None);
    fs::remove_file(&scratch.0).unwrap();
}

#[test]
fn programs_that_share_a_folder_only_see_whole_entries() {
    let scratch = Scratch::new("shared");
    let content = vec![7; 200_000];
    std::thread::scope(|scope| {
        for _ in 0..4 {
            scope.spawn(|| {
                let cache = FileCache::new(&scratch.0, 1 << 20);
                for _ in 0..10 {
                    // Windows may refuse to replace a file another one reads at that moment; the entry in place is as good.
                    let _ = cache.put(&KEY, &[&content]);
                    let seen = cache.get(&KEY);
                    assert!(seen.is_none_or(|seen| seen == content));
                }
            });
        }
    });
    assert_eq!(FileCache::new(&scratch.0, 1 << 20).get(&KEY), Some(content));
    assert_eq!(scratch.files(), 1);
}
