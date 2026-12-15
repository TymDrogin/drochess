//! The published magic numbers behind [`sliders`](super::sliders): one magic
//! factor and one table offset per square, for rooks and bishops.
//!
//! These are Volker Annuss's "fixed shift fancy white magics", posted on
//! TalkChess:
//! <http://www.talkchess.com/forum/viewtopic.php?p=727500&t=64790>, one of
//! the most compact published sets (the technique is described at
//! <https://www.chessprogramming.org/Magic_Bitboards>). "Fixed shift" means every rook
//! square shifts by 64 − 12 and every bishop square by 64 − 9; the offsets
//! let the 128 per-square slices overlap inside one shared table, rooks and
//! bishops together, wherever they store the same attack set. The written
//! entries span 88,772 slots (about 694 KB of `u64`s), 73,195 of them used.
//!
//! Neither site could be reached from the session that wrote this file, so
//! the numbers were copied from the copy in the `shakmaty` crate
//! (`src/magics.rs`, version 0.27.3), which credits the same post. Our own
//! tests check every square against ray-walking, so a wrong digit would fail
//! them. The masks are our own [`ROOK_MASKS`](super::attacks::ROOK_MASKS) and
//! [`BISHOP_MASKS`](super::attacks::BISHOP_MASKS), which match the ones these
//! magics were found for.

/// One square's magic: the factor the masked occupancy is multiplied by, and
/// where that square's slice starts in the shared attack table.
#[derive(Clone, Copy)]
pub(super) struct Magic {
    pub(super) factor: u64,
    pub(super) offset: usize,
}

impl Magic {
    const fn new(factor: u64, offset: usize) -> Self {
        Magic { factor, offset }
    }
}

/// Index bits of a rook square: the shift is `64 - ROOK_BITS`.
pub(super) const ROOK_BITS: u32 = 12;
/// Index bits of a bishop square: the shift is `64 - BISHOP_BITS`.
pub(super) const BISHOP_BITS: u32 = 9;

/// Entries in the shared attack table: the end of the furthest slice, taking
/// each slice as its full `2^bits` entries. That is 90,498, a little more
/// than the 88,772 the written entries span, so that every index the lookup
/// can compute is in bounds without relying on which ones occur.
pub(super) const TABLE_LEN: usize = table_len();

const fn table_len() -> usize {
    let mut len = 0;
    let mut sq = 0;
    while sq < 64 {
        let rook_end = ROOK_MAGICS[sq].offset + (1 << ROOK_BITS);
        let bishop_end = BISHOP_MAGICS[sq].offset + (1 << BISHOP_BITS);
        if rook_end > len {
            len = rook_end;
        }
        if bishop_end > len {
            len = bishop_end;
        }
        sq += 1;
    }
    len
}

#[rustfmt::skip]
pub(super) const ROOK_MAGICS: [Magic; 64] = [
    Magic::new(0x0028_0077_ffeb_fffe, 26304), // a1
    Magic::new(0x2004_0102_0109_7fff, 35520), // b1
    Magic::new(0x0010_0200_1005_3fff, 38592), // c1
    Magic::new(0x0040_0400_0800_4002,  8026), // d1
    Magic::new(0x7fd0_0441_ffff_d003, 22196), // e1
    Magic::new(0x4020_0088_87df_fffe, 80870), // f1
    Magic::new(0x0040_0088_8847_ffff, 76747), // g1
    Magic::new(0x0068_00fb_ff75_fffd, 30400), // h1
    Magic::new(0x0000_2801_0113_ffff, 11115), // a2
    Magic::new(0x0020_0402_01fc_ffff, 18205), // b2
    Magic::new(0x007f_e800_42ff_ffe8, 53577), // c2
    Magic::new(0x0000_1800_217f_ffe8, 62724), // d2
    Magic::new(0x0000_1800_073f_ffe8, 34282), // e2
    Magic::new(0x0000_1800_e05f_ffe8, 29196), // f2
    Magic::new(0x0000_1800_602f_ffe8, 23806), // g2
    Magic::new(0x0000_3000_2fff_ffa0, 49481), // h2
    Magic::new(0x0030_0018_010b_ffff,  2410), // a3
    Magic::new(0x0003_000c_0085_fffb, 36498), // b3
    Magic::new(0x0004_0008_0201_0008, 24478), // c3
    Magic::new(0x0004_0020_2002_0004, 10074), // d3
    Magic::new(0x0001_0020_0200_2001, 79315), // e3
    Magic::new(0x0001_0010_0080_1040, 51779), // f3
    Magic::new(0x0000_0040_4000_8001, 13586), // g3
    Magic::new(0x0000_0068_00cd_fff4, 19323), // h3
    Magic::new(0x0040_2000_1008_0010, 70612), // a4
    Magic::new(0x0000_0800_1004_0010, 83652), // b4
    Magic::new(0x0004_0100_0802_0008, 63110), // c4
    Magic::new(0x0000_0400_2020_0200, 34496), // d4
    Magic::new(0x0002_0080_1010_0100, 84966), // e4
    Magic::new(0x0000_0080_2001_0020, 54341), // f4
    Magic::new(0x0000_0080_2020_0040, 60421), // g4
    Magic::new(0x0000_8200_2000_4020, 86402), // h4
    Magic::new(0x00ff_fd18_0030_0030, 50245), // a5
    Magic::new(0x007f_ff7f_bfd4_0020, 76622), // b5
    Magic::new(0x003f_ffbd_0018_0018, 84676), // c5
    Magic::new(0x001f_ffde_8018_0018, 78757), // d5
    Magic::new(0x000f_ffe0_bfe8_0018, 37346), // e5
    Magic::new(0x0001_0000_8020_2001,   370), // f5
    Magic::new(0x0003_fffb_ff98_0180, 42182), // g5
    Magic::new(0x0001_fffd_ff90_00e0, 45385), // h5
    Magic::new(0x00ff_fefe_ebff_d800, 61659), // a6
    Magic::new(0x007f_fff7_ffc0_1400, 12790), // b6
    Magic::new(0x003f_ffbf_e4ff_e800, 16762), // c6
    Magic::new(0x001f_fff0_1fc0_3000,     0), // d6
    Magic::new(0x000f_ffe7_f8bf_e800, 38380), // e6
    Magic::new(0x0007_ffdf_df3f_f808, 11098), // f6
    Magic::new(0x0003_fff8_5fff_a804, 21803), // g6
    Magic::new(0x0001_fffd_75ff_a802, 39189), // h6
    Magic::new(0x00ff_ffd7_ffeb_ffd8, 58628), // a7
    Magic::new(0x007f_ff75_ff7f_bfd8, 44116), // b7
    Magic::new(0x003f_ff86_3fbf_7fd8, 78357), // c7
    Magic::new(0x001f_ffbf_dfd7_ffd8, 44481), // d7
    Magic::new(0x000f_fff8_1028_0028, 64134), // e7
    Magic::new(0x0007_ffd7_f7fe_ffd8, 41759), // f7
    Magic::new(0x0003_fffc_0c48_0048,  1394), // g7
    Magic::new(0x0001_ffff_afd7_ffd8, 40910), // h7
    Magic::new(0x00ff_ffe4_ffdf_a3ba, 66516), // a8
    Magic::new(0x007f_ffef_7ff3_d3da,  3897), // b8
    Magic::new(0x003f_ffbf_dfef_f7fa,  3930), // c8
    Magic::new(0x001f_ffef_f7fb_fc22, 72934), // d8
    Magic::new(0x0000_0204_0800_1001, 72662), // e8
    Magic::new(0x0007_fffe_ffff_77fd, 56325), // f8
    Magic::new(0x0003_ffff_bf7d_feec, 66501), // g8
    Magic::new(0x0001_ffff_9dff_a333, 14826), // h8
];

#[rustfmt::skip]
pub(super) const BISHOP_MAGICS: [Magic; 64] = [
    Magic::new(0x007f_bfbf_bfbf_bfff,  5378), // a1
    Magic::new(0x0000_a060_4010_07fc,  4093), // b1
    Magic::new(0x0001_0040_0802_0000,  4314), // c1
    Magic::new(0x0000_8060_0400_0000,  6587), // d1
    Magic::new(0x0000_1004_0000_0000,  6491), // e1
    Magic::new(0x0000_21c1_00b2_0000,  6330), // f1
    Magic::new(0x0000_0400_4100_8000,  5609), // g1
    Magic::new(0x0000_0fb0_203f_ff80, 22236), // h1
    Magic::new(0x0000_0401_0040_1004,  6106), // a2
    Magic::new(0x0000_0200_8020_0802,  5625), // b2
    Magic::new(0x0000_0040_1020_2000, 16785), // c2
    Magic::new(0x0000_0080_6004_0000, 16817), // d2
    Magic::new(0x0000_0044_0200_0000,  6842), // e2
    Magic::new(0x0000_0008_0100_8000,  7003), // f2
    Magic::new(0x0000_07ef_e0bf_ff80,  4197), // g2
    Magic::new(0x0000_0008_2082_0020,  7356), // h2
    Magic::new(0x0000_4000_8080_8080,  4602), // a3
    Magic::new(0x0002_1f01_0040_0808,  4538), // b3
    Magic::new(0x0001_8000_c06f_3fff, 29531), // c3
    Magic::new(0x0000_2582_0080_1000, 45393), // d3
    Magic::new(0x0000_2400_8084_0000, 12420), // e3
    Magic::new(0x0000_1800_0c03_fff8, 15763), // f3
    Magic::new(0x0000_0a58_4020_8020,  5050), // g3
    Magic::new(0x0000_0200_0820_8020,  4346), // h3
    Magic::new(0x0000_8040_0081_0100,  6074), // a4
    Magic::new(0x0001_0119_0080_2008,  7866), // b4
    Magic::new(0x0000_8040_0081_0100, 32139), // c4
    Magic::new(0x0001_0040_3c04_03ff, 57673), // d4
    Magic::new(0x0007_8402_a880_2000, 55365), // e4
    Magic::new(0x0000_1010_0080_4400, 15818), // f4
    Magic::new(0x0000_0808_0010_4100,  5562), // g4
    Magic::new(0x0000_4004_c008_2008,  6390), // h4
    Magic::new(0x0001_0101_2000_8020,  7930), // a5
    Magic::new(0x0000_8080_9a00_4010, 13329), // b5
    Magic::new(0x0007_fefe_0881_0010,  7170), // c5
    Magic::new(0x0003_ff0f_833f_c080, 27267), // d5
    Magic::new(0x007f_e080_1900_3042, 53787), // e5
    Magic::new(0x003f_ffef_ea00_3000,  5097), // f5
    Magic::new(0x0000_1010_1000_2080,  6643), // g5
    Magic::new(0x0000_8020_0508_0804,  6138), // h5
    Magic::new(0x0000_8080_80a8_0040,  7418), // a6
    Magic::new(0x0000_1041_0020_0040,  7898), // b6
    Magic::new(0x0003_ffdf_7f83_3fc0, 42012), // c6
    Magic::new(0x0000_0088_4045_0020, 57350), // d6
    Magic::new(0x0000_7ffc_8018_0030, 22813), // e6
    Magic::new(0x007f_ffdd_8014_0028, 56693), // f6
    Magic::new(0x0002_0080_200a_0004,  5818), // g6
    Magic::new(0x0000_1010_1010_0020,  7098), // h6
    Magic::new(0x0007_ffdf_c180_5000,  4451), // a7
    Magic::new(0x0003_ffef_e0c0_2200,  4709), // b7
    Magic::new(0x0000_0008_2080_6000,  4794), // c7
    Magic::new(0x0000_0000_0840_3000, 13364), // d7
    Magic::new(0x0000_0001_0020_2000,  4570), // e7
    Magic::new(0x0000_0040_4080_2000,  4282), // f7
    Magic::new(0x0004_0100_4010_0400, 14964), // g7
    Magic::new(0x0000_6020_6018_03f4,  4026), // h7
    Magic::new(0x0003_ffdf_dfc2_8048,  4826), // a8
    Magic::new(0x0000_0008_2082_0020,  7354), // b8
    Magic::new(0x0000_0000_0820_8060,  4848), // c8
    Magic::new(0x0000_0000_0080_8020, 15946), // d8
    Magic::new(0x0000_0000_0100_2020, 14932), // e8
    Magic::new(0x0000_0004_0100_2008, 16588), // f8
    Magic::new(0x0000_0040_4040_4040,  6905), // g8
    Magic::new(0x007f_ff9f_df7f_f813, 16076), // h8
];
