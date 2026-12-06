use ccb3sum::Hasher;
fn hex(b: &[u8]) -> String {
    b.iter().map(|b| format!("{b:02x}")).collect()
}
#[test]
fn official_vectors() {
    let v: serde_json::Value =
        serde_json::from_str(include_str!("fixtures/test_vectors.json")).unwrap();
    let key: &[u8; 32] = v["key"].as_str().unwrap().as_bytes().try_into().unwrap();
    let context = v["context_string"].as_str().unwrap();
    for c in v["cases"].as_array().unwrap() {
        let n = c["input_len"].as_u64().unwrap() as usize;
        let data: Vec<u8> = (0..n).map(|i| (i % 251) as u8).collect();
        for (mode, base) in [
            ("hash", Hasher::new()),
            ("keyed_hash", Hasher::new_keyed(key)),
            ("derive_key", Hasher::new_derive_key(context)),
        ] {
            for partition in [1, 63, 64, 65, 1024, 4093] {
                let mut h = base.clone();
                h.update(&[]).unwrap();
                for p in data.chunks(partition) {
                    h.update(p).unwrap();
                }
                let mut out = [0; 131];
                h.finalize_xof().fill(&mut out).unwrap();
                assert_eq!(
                    hex(&out),
                    c[mode].as_str().unwrap(),
                    "{n} {mode} {partition}"
                );
                assert_eq!(h.finalize(), out[..32]);
                let mut split = [0; 131];
                let mut r = h.finalize_xof();
                for p in split.chunks_mut(7) {
                    r.fill(p).unwrap();
                }
                assert_eq!(out, split);
            }
        }
    }
}
#[test]
fn differential() {
    let mut seed = 42u64;
    for case in 0..80 {
        let n = case * 1817;
        let data: Vec<u8> = (0..n)
            .map(|_| {
                seed = seed.wrapping_mul(6364136223846793005).wrapping_add(1);
                (seed >> 32) as u8
            })
            .collect();
        for context in ["", "用途: example"] {
            let key = [case as u8; 32];
            let pairs = [
                (Hasher::new(), blake3::Hasher::new()),
                (Hasher::new_keyed(&key), blake3::Hasher::new_keyed(&key)),
                (
                    Hasher::new_derive_key(context),
                    blake3::Hasher::new_derive_key(context),
                ),
            ];
            for (mut ours, mut reference) in pairs {
                for part in data.chunks(997) {
                    ours.update(part).unwrap();
                    reference.update(part);
                }
                for len in [0, 1, 16, 32, 63, 64, 65, 131, 1025] {
                    let mut a = vec![0; len];
                    let mut b = vec![0; len];
                    ours.finalize_xof().fill(&mut a).unwrap();
                    reference.finalize_xof().fill(&mut b);
                    assert_eq!(a, b);
                }
            }
        }
    }
}
#[test]
fn finalize_then_continue() {
    let mut h = Hasher::new();
    h.update(b"a").unwrap();
    assert_eq!(h.finalize(), *blake3::hash(b"a").as_bytes());
    h.update(b"bc").unwrap();
    assert_eq!(h.finalize(), *blake3::hash(b"abc").as_bytes());
}
