/// Shared manifest identity encoder used by both the full parsed scan and the
/// lightweight warm inventory path. Keeping the byte-level encoding in one
/// place prevents a warm cache from being accepted under a subtly different
/// identity definition.
pub(crate) struct ManifestIdentityHasher {
    hasher: blake3::Hasher,
}

impl ManifestIdentityHasher {
    pub(crate) fn new(package_count: usize, total_resources: usize) -> Self {
        let mut hasher = blake3::Hasher::new();
        hasher.update(b"ts4accel-manifest-identity-v2");
        hasher.update(&(package_count as u64).to_le_bytes());
        hasher.update(&(total_resources as u64).to_le_bytes());
        Self { hasher }
    }

    #[allow(clippy::too_many_arguments)]
    pub(crate) fn add_package(
        &mut self,
        canonical_path: &str,
        priority: i32,
        rule_ordinal: u64,
        load_sequence: u64,
        size_bytes: u64,
        modified_ns: u128,
        integrity_token: &str,
        fingerprint: &str,
        safety_class: &str,
        parse_error: Option<&str>,
    ) {
        self.hasher
            .update(&(canonical_path.len() as u64).to_le_bytes());
        self.hasher.update(canonical_path.as_bytes());
        self.hasher.update(&priority.to_le_bytes());
        self.hasher.update(&rule_ordinal.to_le_bytes());
        self.hasher.update(&load_sequence.to_le_bytes());
        self.hasher.update(&size_bytes.to_le_bytes());
        self.hasher.update(&modified_ns.to_le_bytes());
        self.hasher
            .update(&(integrity_token.len() as u64).to_le_bytes());
        self.hasher.update(integrity_token.as_bytes());
        self.hasher.update(fingerprint.as_bytes());
        self.hasher.update(safety_class.as_bytes());
        if let Some(error) = parse_error {
            self.hasher.update(error.as_bytes());
        }
        self.hasher.update(&[0]);
    }

    pub(crate) fn finish(self) -> String {
        self.hasher.finalize().to_hex().to_string()
    }
}
