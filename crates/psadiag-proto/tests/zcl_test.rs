use psadiag_proto::ZclFile;
use std::env;
use std::fs;
use std::path::Path;

fn get_corpus_dir() -> Option<std::path::PathBuf> {
    if let Ok(dir) = env::var("PSADIAG_ZCL_DIR") {
        let path = Path::new(&dir);
        if path.exists() && path.is_dir() {
            return Some(path.to_path_buf());
        }
    }

    let fallback = Path::new(r"D:\CITROEN\_scratch\db702\APP\LEXIA\DICO\citroen");
    if fallback.exists() && fallback.is_dir() {
        return Some(fallback.to_path_buf());
    }

    None
}

#[test]
#[ignore]
fn test_zcl_corpus_all_files() {
    let corpus_dir = match get_corpus_dir() {
        Some(dir) => dir,
        None => {
            eprintln!("Skipping corpus test: PSADIAG_ZCL_DIR not set and fallback directory not found");
            return;
        }
    };

    let mut parsed = 0;
    let mut failed = 0;
    let mut tags = std::collections::HashSet::new();
    let mut dicodfr_verified = false;

    for entry in fs::read_dir(&corpus_dir).expect("Failed to read corpus directory") {
        let entry = entry.expect("Failed to read directory entry");
        let path = entry.path();

        if path.extension().and_then(|s| s.to_str()) != Some("zcl") {
            continue;
        }

        let filename = path.file_name().unwrap().to_string_lossy().to_string();

        match ZclFile::open(&path) {
            Ok(zcl) => {
                parsed += 1;
                let tag_str = zcl.header().tag_str();
                tags.insert(tag_str.trim_end_matches('\n').to_string());

                if filename.eq_ignore_ascii_case("dicodFR.zcl") {
                    dicodfr_verified = true;
                    assert_eq!(
                        zcl.len(),
                        65536,
                        "dicodFR.zcl should have 65536 records, got {}",
                        zcl.len()
                    );
                    let entry0 = zcl.get(0).expect("Entry 0 should exist");
                    assert!(
                        entry0.starts_with("ThesoDiag"),
                        "Entry 0 of dicodFR.zcl should start with 'ThesoDiag', got: {}",
                        entry0
                    );
                }
            }
            Err(e) => {
                failed += 1;
                eprintln!("Failed to parse {}: {}", filename, e);
            }
        }
    }

    println!("Corpus verification results:");
    println!("  Files parsed: {}", parsed);
    println!("  Files failed: {}", failed);
    println!("  Distinct tags found: {:?}", tags);

    assert_eq!(failed, 0, "All ZCL files should parse successfully");
    assert!(parsed > 0, "Should have parsed at least one file");
    let expected_tags: std::collections::HashSet<String> = vec!["CITTA=0", "CITTD=0", "CITTS=0"]
            .into_iter()
            .map(|s| s.to_string())
            .collect();
    assert_eq!(
        tags, expected_tags,
        "Expected exactly the three known tag families"
    );
    assert!(dicodfr_verified, "dicodFR.zcl should have been found and verified");
}

#[test]
#[ignore]
fn test_zcl_corpus_tag_distribution() {
    let corpus_dir = match get_corpus_dir() {
        Some(dir) => dir,
        None => {
            eprintln!("Skipping corpus test: PSADIAG_ZCL_DIR not set and fallback directory not found");
            return;
        }
    };

    let mut tag_counts = std::collections::HashMap::new();

    for entry in fs::read_dir(&corpus_dir).expect("Failed to read corpus directory") {
        let entry = entry.expect("Failed to read directory entry");
        let path = entry.path();

        if path.extension().and_then(|s| s.to_str()) != Some("zcl") {
            continue;
        }

        if let Ok(zcl) = ZclFile::open(&path) {
            let tag_str = zcl.header().tag_str().trim_end_matches('\n').to_string();
            *tag_counts.entry(tag_str).or_insert(0) += 1;
        }
    }

    println!("Tag distribution:");
    for (tag, count) in &tag_counts {
        println!("  {}: {} files", tag, count);
    }

    assert_eq!(tag_counts.len(), 3, "Should have exactly 3 tag families");
    assert!(tag_counts.contains_key("CITTA=0"));
    assert!(tag_counts.contains_key("CITTD=0"));
    assert!(tag_counts.contains_key("CITTS=0"));
}