use std::path::PathBuf;
use std::process::Command;

mod reader_template {
    use super::*;

    fn template_path() -> PathBuf {
        PathBuf::from(env!("CARGO_MANIFEST_DIR")).join("../../reader/builtin.html")
    }

    fn template() -> String {
        std::fs::read_to_string(template_path()).expect("reader/builtin.html")
    }

    #[test]
    fn size_at_most_50_kib() {
        assert!(template().len() <= 51_200);
    }

    #[test]
    fn no_network_references() {
        let t = template();
        assert!(!t.contains("http://") && !t.contains("https://"));
    }

    #[test]
    fn placeholder_once_inside_data_script() {
        let t = template();
        assert_eq!(t.matches("/*FLOPDY:DATA*/null").count(), 1);
        assert_eq!(t.matches("/*FLOPDY:DATA*/").count(), 1);
        let open = r#"<script type="application/json" id="flopdy-data">"#;
        let i = t.find(open).expect("data script");
        let rest = &t[i + open.len()..];
        assert!(rest.starts_with("/*FLOPDY:DATA*/null</script>"));
    }

    /// Runs the page script in Node against a gzip sample. Skipped without node.
    #[test]
    fn reader_js_decodes_sample_in_node() {
        if Command::new("node").arg("--version").output().is_err() {
            eprintln!("node not found: skipped");
            return;
        }
        let dir = PathBuf::from(env!("CARGO_MANIFEST_DIR")).join("tests/reader_check.js");
        let out = Command::new("node").arg(&dir).arg(template_path()).output().unwrap();
        assert!(out.status.success(), "{}{}", String::from_utf8_lossy(&out.stdout), String::from_utf8_lossy(&out.stderr));
    }

}
