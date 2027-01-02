// SPDX-License-Identifier: GPL-3.0-or-later

//! Written by `art/buildings/small_glb4.py`.

use crate::sheet::Sheet;

pub static WARES: Sheet = Sheet::new(include_bytes!("../folk/wares4.png"), [88, 1], [22, 32]);

pub static LAND: Sheet = Sheet::new(include_bytes!("../folk/land4.png"), [14, 5], [70, 74]);
