// Ported from JSettlers (https://github.com/paulwedeck/settlers-remake), commit 6ad8c4230a4a
// Copyright (c) 2018
// The original is under the MIT License, see LICENSE-JSETTLERS.

//! Which sequence and picture numbers of the Gold Edition sit where in other
//! editions. Runs of `(gold number, number in that edition, length)`; numbers
//! outside every run are missing there.

use super::FileMapping;

pub(super) type Edition = (i64, &'static str, &'static [(u8, FileMapping)]);

#[rustfmt::skip]
pub(super) static EDITIONS: &[Edition] = &[
    (-7625624354234896191, "demo of the Amazons add-on", &[
        (0, FileMapping { settler_count: 0, settlers: &[], gui_count: 0, gui: &[] }),
        (1, FileMapping { settler_count: 140, settlers: &[(0, 0, 140)], gui_count: 0, gui: &[] }),
        (2, FileMapping { settler_count: 46, settlers: &[(0, 0, 46)], gui_count: 30, gui: &[(0, 0, 30)] }),
        (3, FileMapping { settler_count: 2, settlers: &[(0, 0, 2)], gui_count: 441, gui: &[(0, 0, 441)] }),
        (4, FileMapping { settler_count: 19, settlers: &[(0, 0, 19)], gui_count: 0, gui: &[] }),
        (5, FileMapping { settler_count: 0, settlers: &[], gui_count: 0, gui: &[] }),
        (6, FileMapping { settler_count: 19, settlers: &[(0, 0, 19)], gui_count: 0, gui: &[] }),
        (7, FileMapping { settler_count: 0, settlers: &[], gui_count: 0, gui: &[] }),
        (8, FileMapping { settler_count: 0, settlers: &[], gui_count: 0, gui: &[] }),
        (9, FileMapping { settler_count: 0, settlers: &[], gui_count: 0, gui: &[] }),
        (10, FileMapping { settler_count: 60, settlers: &[(0, 0, 60)], gui_count: 0, gui: &[] }),
        (11, FileMapping { settler_count: 239, settlers: &[(0, 0, 239)], gui_count: 0, gui: &[] }),
        (12, FileMapping { settler_count: 34, settlers: &[(0, 0, 34)], gui_count: 0, gui: &[] }),
        (13, FileMapping { settler_count: 66, settlers: &[(0, 0, 66)], gui_count: 0, gui: &[] }),
        (14, FileMapping { settler_count: 0, settlers: &[], gui_count: 282, gui: &[(0, 0, 120), (120, 126, 162)] }),
        (15, FileMapping { settler_count: 0, settlers: &[], gui_count: 0, gui: &[] }),
        (16, FileMapping { settler_count: 0, settlers: &[], gui_count: 0, gui: &[] }),
        (17, FileMapping { settler_count: 0, settlers: &[], gui_count: 0, gui: &[] }),
        (40, FileMapping { settler_count: 62, settlers: &[(0, 0, 62)], gui_count: 0, gui: &[] }),
        (41, FileMapping { settler_count: 351, settlers: &[(0, 0, 351)], gui_count: 0, gui: &[] }),
        (42, FileMapping { settler_count: 32, settlers: &[(0, 0, 32)], gui_count: 0, gui: &[] }),
        (43, FileMapping { settler_count: 66, settlers: &[(0, 0, 66)], gui_count: 0, gui: &[] }),
        (44, FileMapping { settler_count: 0, settlers: &[], gui_count: 285, gui: &[(0, 0, 285)] }),
        (45, FileMapping { settler_count: 0, settlers: &[], gui_count: 0, gui: &[] }),
        (46, FileMapping { settler_count: 10, settlers: &[(0, 0, 10)], gui_count: 0, gui: &[] }),
        (47, FileMapping { settler_count: 0, settlers: &[], gui_count: 0, gui: &[] }),
        (48, FileMapping { settler_count: 4, settlers: &[(0, 0, 4)], gui_count: 4, gui: &[(0, 0, 4)] }),
        (99, FileMapping { settler_count: 0, settlers: &[], gui_count: 0, gui: &[] }),
    ]),
    (6376138551096373171, "multiplayer demo", &[
        (0, FileMapping { settler_count: 0, settlers: &[], gui_count: 0, gui: &[] }),
        (1, FileMapping { settler_count: 140, settlers: &[(0, 0, 89), (91, 89, 41), (134, 130, 6)], gui_count: 0, gui: &[] }),
        (2, FileMapping { settler_count: 46, settlers: &[(0, 0, 45)], gui_count: 30, gui: &[(0, 0, 7), (9, 7, 2), (13, 9, 12), (26, 21, 4)] }),
        (3, FileMapping { settler_count: 2, settlers: &[(0, 0, 2)], gui_count: 441, gui: &[(0, 0, 243), (246, 246, 9), (258, 258, 12), (271, 271, 170)] }),
        (4, FileMapping { settler_count: 19, settlers: &[(0, 0, 19)], gui_count: 0, gui: &[] }),
        (5, FileMapping { settler_count: 0, settlers: &[], gui_count: 0, gui: &[] }),
        (6, FileMapping { settler_count: 19, settlers: &[(0, 0, 8), (15, 8, 4)], gui_count: 0, gui: &[] }),
        (7, FileMapping { settler_count: 0, settlers: &[], gui_count: 0, gui: &[] }),
        (8, FileMapping { settler_count: 0, settlers: &[], gui_count: 0, gui: &[] }),
        (9, FileMapping { settler_count: 0, settlers: &[], gui_count: 0, gui: &[] }),
        (10, FileMapping { settler_count: 60, settlers: &[(0, 0, 60)], gui_count: 0, gui: &[] }),
        (11, FileMapping { settler_count: 239, settlers: &[(0, 0, 172), (172, 173, 46), (218, 22, 1), (219, 220, 12)], gui_count: 0, gui: &[] }),
        (12, FileMapping { settler_count: 34, settlers: &[(0, 0, 25), (26, 26, 8)], gui_count: 0, gui: &[] }),
        (13, FileMapping { settler_count: 66, settlers: &[(0, 0, 66)], gui_count: 0, gui: &[] }),
        (14, FileMapping { settler_count: 0, settlers: &[], gui_count: 282, gui: &[(0, 0, 126), (132, 126, 150)] }),
        (15, FileMapping { settler_count: 0, settlers: &[], gui_count: 0, gui: &[] }),
        (16, FileMapping { settler_count: 0, settlers: &[], gui_count: 0, gui: &[] }),
        (17, FileMapping { settler_count: 0, settlers: &[], gui_count: 0, gui: &[] }),
        (20, FileMapping { settler_count: 61, settlers: &[], gui_count: 0, gui: &[] }),
        (21, FileMapping { settler_count: 227, settlers: &[], gui_count: 0, gui: &[] }),
        (22, FileMapping { settler_count: 39, settlers: &[], gui_count: 0, gui: &[] }),
        (23, FileMapping { settler_count: 48, settlers: &[], gui_count: 0, gui: &[] }),
        (24, FileMapping { settler_count: 0, settlers: &[], gui_count: 276, gui: &[] }),
        (25, FileMapping { settler_count: 0, settlers: &[], gui_count: 0, gui: &[] }),
        (26, FileMapping { settler_count: 0, settlers: &[], gui_count: 0, gui: &[] }),
        (27, FileMapping { settler_count: 0, settlers: &[], gui_count: 0, gui: &[] }),
        (30, FileMapping { settler_count: 61, settlers: &[], gui_count: 0, gui: &[] }),
        (31, FileMapping { settler_count: 245, settlers: &[], gui_count: 0, gui: &[] }),
        (32, FileMapping { settler_count: 34, settlers: &[], gui_count: 0, gui: &[] }),
        (33, FileMapping { settler_count: 50, settlers: &[], gui_count: 0, gui: &[] }),
        (34, FileMapping { settler_count: 0, settlers: &[], gui_count: 291, gui: &[] }),
        (35, FileMapping { settler_count: 0, settlers: &[], gui_count: 0, gui: &[] }),
        (36, FileMapping { settler_count: 35, settlers: &[], gui_count: 0, gui: &[] }),
        (37, FileMapping { settler_count: 0, settlers: &[], gui_count: 0, gui: &[] }),
        (99, FileMapping { settler_count: 0, settlers: &[], gui_count: 0, gui: &[] }),
    ]),
];
