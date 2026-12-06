//! Canonical placed views, before either compact or whole-view interning.
//! Clear known padding only; console extensions are not padding by proof.

use super::View;

impl View {
    /// Single construction path for title-written placed SRV/UAV/mip views.
    pub(crate) fn placed(unordered: bool, resource: [u32; 14], mut desc: [u32; 16]) -> Self {
        clear_view_padding(unordered, &mut desc);
        Self::Placed(unordered, crate::resource::placed_desc_key(&resource), desc)
    }
}

/// End of the active D3D12 union member, in 32-bit words. Unknown
/// dimensions retain the entire union. Words 10..16 are the address or
/// mip handle and console fields, and are not changed.
fn clear_view_padding(unordered: bool, desc: &mut [u32; 16]) {
    let end = if unordered {
        match desc[1] {
            1 => 9,     // Buffer: FirstElement, count, stride, counter offset, flags
            2 | 6 => 3, // Texture1D, Texture2DMS
            3 | 8 => 5, // Texture1DArray, Texture3D
            4 | 7 => 4, // Texture2D, Texture2DMSArray
            5 => 6,     // Texture2DArray
            _ => 10,
        }
    } else {
        desc[3] = 0; // alignment gap, not part of the SRV union
        match desc[1] {
            1 | 3 | 10 => 9, // Buffer, Texture1DArray, TextureCubeArray
            2 | 8 | 9 => 7,  // Texture1D, Texture3D, TextureCube
            4 => 8,          // Texture2D
            6 => 5,          // Texture2DMS (preserve its declared member)
            7 | 11 => 6,     // Texture2DMSArray, raytracing acceleration structure
            _ => 10,         // Texture2DArray or unknown
        }
    };
    desc[end..10].fill(0);
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::descriptor::{view_at, words_for};
    use std::collections::BTreeSet;

    #[test]
    fn padding_variants_share_a_record_on_each_address_path() {
        for address in [0x1234_5678u64, crate::mips::HANDLE | 0x0100_1234, 1 << 44] {
            for unordered in [false, true] {
                let mut resource = [0u32; 14];
                resource[0] = 3; // Texture2D
                let mut desc = [0u32; 16];
                desc[1] = 4; // Texture2D SRV/UAV
                if !unordered { desc[5] = 4; }
                desc[10] = address as u32;
                desc[11] = (address >> 32) as u32;
                desc[12..].copy_from_slice(&[11, 12, 13, 14]);
                let clean = View::placed(unordered, resource, desc);
                let mut records = BTreeSet::new();
                for noise in 0..4096 {
                    resource[1] = noise;
                    resource[13] = noise;
                    if unordered {
                        desc[4..10].fill(noise);
                    } else {
                        desc[3] = noise;
                        desc[8..10].fill(noise);
                    }
                    let words = words_for(View::placed(unordered, resource, desc));
                    assert_eq!(view_at(words[0], words[1]), Some(clean.clone()));
                    records.insert(words);
                }
                assert_eq!(records.len(), 1, "address {address:#x}, UAV={unordered}");
            }
        }
    }

    #[test]
    fn live_fields_survive_for_both_union_layouts() {
        for (unordered, dimension, last_used) in [
            (false, 1, 8), (false, 2, 6), (false, 3, 8),
            (false, 4, 7), (false, 5, 9), (false, 6, 4),
            (false, 7, 5), (false, 8, 6), (false, 9, 6),
            (false, 10, 8), (false, 11, 5), (false, 99, 9),
            (true, 1, 8), (true, 2, 2), (true, 3, 4),
            (true, 4, 3), (true, 5, 5), (true, 6, 2),
            (true, 7, 3), (true, 8, 4), (true, 99, 9),
        ] {
            let mut desc = std::array::from_fn(|i| i as u32 + 1);
            desc[1] = dimension;
            let original = desc;
            clear_view_padding(unordered, &mut desc);
            for (i, &word) in desc.iter().enumerate() {
                let padding = (!unordered && i == 3) || (i > last_used && i < 10);
                assert_eq!(word, if padding { 0 } else { original[i] },
                    "UAV={unordered}, dimension={dimension}, word={i}");
            }
            let canonical = desc;
            clear_view_padding(unordered, &mut desc);
            assert_eq!(desc, canonical, "canonicalization is idempotent");
        }
    }

    #[test]
    fn distinct_live_fields_and_console_extensions_keep_distinct_records() {
        // Preserve the build 5 regression for Texture1DArray MinLODClamp.
        // Also verify that neither compact nor whole keys discard extensions.
        for address in [0x1234_5678u64, crate::mips::HANDLE | 0x0100_1234, 1 << 44] {
            let resource = [0u32; 14];
            let mut a = [0u32; 16];
            a[1] = 3;
            a[8] = 2.0f32.to_bits();
            a[10] = address as u32;
            a[11] = (address >> 32) as u32;
            let first = words_for(View::placed(false, resource, a));
            let mut b = a;
            b[8] = 3.0f32.to_bits();
            assert_ne!(first, words_for(View::placed(false, resource, b)));
            for i in 12..16 {
                let mut b = a;
                b[i] = 1;
                let view = View::placed(false, resource, b);
                let words = words_for(view.clone());
                assert_ne!(first, words);
                assert_eq!(view_at(words[0], words[1]), Some(view));
            }
        }
    }
}
