//! The program digest's vectors (S-02.3 of `docs/plans/hyalos-kernel-engine`, Slice 1): one changed
//! byte of the guest, the contract or a code record changes it, and a changed data record does not.
//! Each expected value was computed outside this crate by `RECORD.md`'s recipe ("Program digest"),
//! with these shell variables:
//!
//! ```text
//! G=$(printf '\\x11%.0s' $(seq 32))        # the guest hash, 32 bytes of 0x11
//! C='{"asks":[],"may_touch":[1],"questions":1,"code":1,"accepts":{"records":2,"record_bytes":8,"bytes":16},"returns":{"bytes":64}}'
//! r() { printf "hyalos.program/1\0\0\0\0\0\0\0\x10hyalos.profile/2$1\0\0\0\0\0\0\0\x02\0\0\0\0\0\0\0\x7d$2\0\0\0\0\0\0\0\x01$3" | sha256sum; }
//! ```

use hyalos_audit::program_digest;

const CONTRACT: &str = r#"{"asks":[],"may_touch":[1],"questions":1,"code":1,"accepts":{"records":2,"record_bytes":8,"bytes":16},"returns":{"bytes":64}}"#;

/// `r "$G" "$C" c`
const BASE: &str = "a26c0c65d2e5a2dfdcd2ff9395b24eb9565808fd018e8a5809ae90faabc8de38";
/// `r "$(printf '\\x11%.0s' $(seq 31))\x12" "$C" c`: the guest hash's last byte changed.
const GUEST_CHANGED: &str = "36155329e141a4bc0b7e38554eec0213d2f1b96d115c45ad599a9b842f5049a1";
/// `r "$G" "${C/\"questions\":1/\"questions\":2}" c`: one byte of the contract's `questions`.
const CONTRACT_CHANGED: &str = "3ae0bdcd03eed0298fd40b13186b93013f1b8f051eaa1b98adf767c90cd6a873";
/// `r "$G" "$C" C`: the one code record's byte changed.
const CODE_CHANGED: &str = "9df44232632870a89e7943f4b92df45aa666dc1e58b52f1823476a67bdee21ac";

fn guest(last: &str) -> String {
    format!("{}{last}", "11".repeat(31))
}

fn inputs(contract: &str, code: &[u8], data: &[&[u8]]) -> Vec<Vec<u8>> {
    let mut records = vec![contract.as_bytes().to_vec(), code.to_vec()];
    records.extend(data.iter().map(|d| d.to_vec()));
    records
}

#[test]
fn engine_s_02_3_e1_one_changed_byte_of_guest_contract_or_code_changes_the_digest() {
    let data: &[&[u8]] = &[b"d1", b"d2"];
    let digest = |g: &str, c: &str, code: &[u8]| program_digest(&guest(g), &inputs(c, code, data));
    assert_eq!(digest("11", CONTRACT, b"c").as_deref(), Some(BASE));
    assert_eq!(digest("12", CONTRACT, b"c").as_deref(), Some(GUEST_CHANGED));
    let questions = CONTRACT.replace("\"questions\":1", "\"questions\":2");
    assert_eq!(
        digest("11", &questions, b"c").as_deref(),
        Some(CONTRACT_CHANGED)
    );
    assert_eq!(digest("11", CONTRACT, b"C").as_deref(), Some(CODE_CHANGED));
}

#[test]
fn engine_s_02_3_e2_a_changed_data_record_leaves_the_digest() {
    let g = guest("11");
    let sets: [&[&[u8]]; 4] = [&[], &[b"d1", b"d2"], &[b"fresh", b"d2"], &[b"d1", b"D2"]];
    for data in sets {
        assert_eq!(
            program_digest(&g, &inputs(CONTRACT, b"c", data)).as_deref(),
            Some(BASE)
        );
    }
}

#[test]
fn engine_s_02_3_no_digest_without_a_contract_and_its_code_records() {
    let g = guest("11");
    // Not canonical: a space after the first brace.
    let spaced = CONTRACT.replacen('{', "{ ", 1);
    assert_eq!(program_digest(&g, &inputs(&spaced, b"c", &[])), None);
    assert_eq!(program_digest(&g, &[CONTRACT.as_bytes().to_vec()]), None);
    assert_eq!(program_digest(&g, &[]), None);
    assert_eq!(
        program_digest("not hex", &inputs(CONTRACT, b"c", &[])),
        None
    );
}
