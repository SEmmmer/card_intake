use super::records::{self, Record};
use serde::Serialize;
use std::collections::HashMap;

#[derive(Debug, Serialize)]
pub struct MemorySummary {
    pub sections: usize,
    pub records: usize,
    pub varying: usize,
}

#[derive(Debug, Serialize)]
pub struct MemoryValue {
    pub raw: String,
    pub sections: Vec<usize>,
}

type Key = (u16, u16, u16, usize);

#[derive(Default)]
struct Values<'a> {
    variants: HashMap<&'a [u8], Vec<usize>>,
    present: usize,
}

impl Values<'_> {
    fn varies(&self, total: usize) -> bool {
        self.variants.len() > 1 || self.present != total
    }
}

/// Compare bytes across memory sections. Section zero is the global setup.
/// An ID may occur more than once and may have a different shape in another section.
pub(super) struct Memories<'a> {
    records: HashMap<Key, Values<'a>>,
    total: usize,
}

impl<'a> Memories<'a> {
    pub fn new(sections: &[Vec<Record<'a>>]) -> Option<Self> {
        let memories = sections.get(1..)?;
        if memories.len() < 2 {
            return None;
        }
        let mut records = HashMap::<Key, Values<'a>>::new();
        for (index, rows) in memories.iter().enumerate() {
            let mut occurrences = HashMap::<u16, usize>::new();
            for r in rows {
                let occurrence = occurrences.entry(r.id).or_default();
                let values = records
                    .entry((r.id, r.size, r.count, *occurrence))
                    .or_default();
                *occurrence += 1;
                values.present += 1;
                values.variants.entry(r.data).or_default().push(index + 1);
            }
        }
        Some(Self {
            records,
            total: memories.len(),
        })
    }

    pub fn summary(&self) -> MemorySummary {
        MemorySummary {
            sections: self.total,
            records: self.records.len(),
            varying: self
                .records
                .values()
                .filter(|v| v.varies(self.total))
                .count(),
        }
    }

    pub fn variants(&self, r: Record<'_>, occurrence: usize) -> Option<Vec<MemoryValue>> {
        let values = self.records.get(&(r.id, r.size, r.count, occurrence))?;
        if !values.varies(self.total) {
            return None;
        }
        let mut variants: Vec<_> = values
            .variants
            .iter()
            .map(|(&bytes, sections)| {
                let raw = if bytes.len() <= 24 {
                    records::hex(bytes)
                } else {
                    use sha2::{Digest, Sha256};
                    format!(
                        "{}… ({} bytes, SHA-256 {:x})",
                        records::hex(&bytes[..12]),
                        bytes.len(),
                        Sha256::digest(bytes)
                    )
                };
                MemoryValue {
                    raw,
                    sections: sections.clone(),
                }
            })
            .collect();
        variants.sort_by_key(|v| v.sections[0]);
        if values.present < self.total {
            let mut present = vec![false; self.total + 1];
            for v in &variants {
                for &index in &v.sections {
                    present[index] = true;
                }
            }
            variants.push(MemoryValue {
                raw: "Absent".into(),
                sections: (1..=self.total).filter(|&i| !present[i]).collect(),
            });
        }
        Some(variants)
    }
}
